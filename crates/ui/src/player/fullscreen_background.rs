use gtk::{gdk, glib, graphene, prelude::*, subclass::prelude::*};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

const TRANSITION: Duration = Duration::from_millis(700);
/// The longer side the cover is blurred at before it is drawn over the window.
const BLUR_SIZE: f32 = 512.0;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Background {
        pub current_paintable: RefCell<Option<gdk::Paintable>>,
        pub current_source: RefCell<Option<gdk::Texture>>,
        pub current_texture: RefCell<Option<gdk::Texture>>,
        pub previous_texture: RefCell<Option<gdk::Texture>>,
        pub current_color: Cell<[f32; 3]>,
        pub previous_color: Cell<[f32; 3]>,
        pub target_color: Cell<[f32; 3]>,
        pub start_time: Cell<Option<Instant>>,
        pub tick_id: RefCell<Option<gtk::TickCallbackId>>,
        pub image: Cell<bool>,
        pub blur: Cell<f64>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Background {
        const NAME: &'static str = "RufinFullscreenBackground";
        type Type = super::FullscreenBackground;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Background {
        fn dispose(&self) {
            if let Some(tick) = self.tick_id.borrow_mut().take() {
                tick.remove();
            }
        }
    }

    impl WidgetImpl for Background {
        fn unmap(&self) {
            if let Some(tick) = self.tick_id.borrow_mut().take() {
                tick.remove();
            }
            self.start_time.set(None);
            self.previous_texture.borrow_mut().take();
            self.previous_color.set(self.target_color.get());
            self.current_color.set(self.target_color.get());
            self.parent_unmap();
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let obj = self.obj();
            let (width, height) = (obj.width() as f32, obj.height() as f32);
            if width <= 0.0 || height <= 0.0 {
                return;
            }
            let bounds = graphene::Rect::new(0.0, 0.0, width, height);
            let dark = adw::StyleManager::default().is_dark();
            // The picture spans the window, and this widget shows the part it covers, so the
            // header, the player and the bar each draw their slice of one background.
            let window = obj
                .root()
                .and_then(|root| {
                    let origin = obj.compute_point(&root, &graphene::Point::zero())?;
                    Some(graphene::Rect::new(
                        -origin.x(),
                        -origin.y(),
                        root.width() as f32,
                        root.height() as f32,
                    ))
                })
                .unwrap_or(bounds);

            let t = if let Some(start) = self.start_time.get() {
                let p = if obj.settings().is_gtk_enable_animations() {
                    (start.elapsed().as_secs_f32() / TRANSITION.as_secs_f32()).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                if p >= 1.0 {
                    self.start_time.set(None);
                    self.previous_texture.borrow_mut().take();
                    self.previous_color.set(self.target_color.get());
                    1.0
                } else {
                    p * p * (3.0 - 2.0 * p) // smoothstep
                }
            } else {
                1.0
            };

            let [r0, g0, b0] = self.previous_color.get();
            let [r1, g1, b1] = self.target_color.get();
            let color = [r0 + (r1 - r0) * t, g0 + (g1 - g0) * t, b0 + (b1 - b0) * t];
            self.current_color.set(color);

            let tone = |c: f32| super::tone(c, dark);
            snapshot.append_color(
                &gdk::RGBA::new(tone(color[0]), tone(color[1]), tone(color[2]), 1.0),
                &bounds,
            );

            if self.image.get() {
                let base_opacity = 0.25;
                let blur = self.blur.get();
                if t < 1.0
                    && let Some(prev) = self.previous_texture.borrow().as_ref()
                {
                    draw_cover(
                        snapshot,
                        &blurred(obj.upcast_ref(), prev, blur),
                        &bounds,
                        base_opacity * (1.0 - t),
                        &window,
                    );
                }
                if let Some(curr) = self.current_texture.borrow().as_ref() {
                    draw_cover(
                        snapshot,
                        &blurred(obj.upcast_ref(), curr, blur),
                        &bounds,
                        base_opacity * t,
                        &window,
                    );
                }
            }
        }
    }

    /// The cover blurred once at a small size and kept for the header's, the player's and the
    /// bar's slices. Scaled over the window it stays smooth, where blurring the window-sized
    /// cover would cost again each time a slice redraws.
    fn blurred(widget: &gtk::Widget, texture: &gdk::Texture, blur: f64) -> gdk::Texture {
        thread_local! {
            static BLURRED: RefCell<Vec<(gdk::Texture, u64, gdk::Texture)>> =
                const { RefCell::new(Vec::new()) };
        }
        if blur <= 0.0 {
            return texture.clone();
        }
        let key = blur.to_bits();
        let kept = BLURRED.with_borrow(|kept| {
            kept.iter()
                .find(|(source, blur, _)| source == texture && *blur == key)
                .map(|(_, _, blurred)| blurred.clone())
        });
        if let Some(kept) = kept {
            return kept;
        }
        let Some(renderer) = widget.native().and_then(|native| native.renderer()) else {
            return texture.clone();
        };
        let (width, height) = (texture.width() as f32, texture.height() as f32);
        let fit = BLUR_SIZE / width.max(height);
        let (width, height) = ((width * fit).max(1.0), (height * fit).max(1.0));
        let sigma = blur as f32 * width.max(height);
        // Drawn past its edges, so the blur reaches more cover there and not the transparency
        // around it.
        let reach = 3.0 * sigma;
        let bounds = graphene::Rect::new(0.0, 0.0, width, height);
        let snapshot = gtk::Snapshot::new();
        snapshot.push_clip(&bounds);
        // GSK takes a blur's radius, twice its standard deviation.
        snapshot.push_blur(f64::from(2.0 * sigma));
        snapshot.append_texture(
            texture,
            &graphene::Rect::new(-reach, -reach, width + 2.0 * reach, height + 2.0 * reach),
        );
        snapshot.pop();
        snapshot.pop();
        let Some(node) = snapshot.to_node() else {
            return texture.clone();
        };
        let blurred = renderer.render_texture(node, Some(&bounds));
        // The cover and the one it crossfades from.
        BLURRED.with_borrow_mut(|kept| {
            if kept.len() >= 2 {
                kept.remove(0);
            }
            kept.push((texture.clone(), key, blurred.clone()));
        });
        blurred
    }

    fn draw_cover(
        snapshot: &gtk::Snapshot,
        texture: &gdk::Texture,
        bounds: &graphene::Rect,
        opacity: f32,
        window: &graphene::Rect,
    ) {
        if opacity <= 0.001 {
            return;
        }
        let (width, height) = (window.width(), window.height());
        let scale = (width / texture.width() as f32).max(height / texture.height() as f32);
        let (w, h) = (
            texture.width() as f32 * scale,
            texture.height() as f32 * scale,
        );
        snapshot.push_clip(bounds);
        snapshot.push_opacity(f64::from(opacity));
        snapshot.append_texture(
            texture,
            &graphene::Rect::new(
                window.x() + (width - w) / 2.0,
                window.y() + (height - h) / 2.0,
                w,
                h,
            ),
        );
        snapshot.pop();
        snapshot.pop();
    }
}

glib::wrapper! {
    pub struct FullscreenBackground(ObjectSubclass<imp::Background>)
        @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

/// The cover's color, darkened under the dark style's light text and paled under the light
/// style's dark text, keeping enough of it to show.
pub fn tone(c: f32, dark: bool) -> f32 {
    if dark {
        c * 0.22
    } else {
        1.0 - (1.0 - c) * 0.45
    }
}

impl FullscreenBackground {
    pub fn color(&self) -> [f32; 3] {
        self.imp().target_color.get()
    }

    /// The colour as the fade between covers shows it now.
    pub fn shown_color(&self) -> [f32; 3] {
        let imp = self.imp();
        let Some(start) = imp.start_time.get() else {
            return imp.target_color.get();
        };
        let p = (start.elapsed().as_secs_f32() / TRANSITION.as_secs_f32()).clamp(0.0, 1.0);
        let p = if self.settings().is_gtk_enable_animations() {
            p * p * (3.0 - 2.0 * p)
        } else {
            1.0
        };
        let (from, to) = (imp.previous_color.get(), imp.target_color.get());
        std::array::from_fn(|i| from[i] + (to[i] - from[i]) * p)
    }

    /// Whether the colour is fading to a new cover's.
    pub fn fading(&self) -> bool {
        self.imp()
            .start_time
            .get()
            .is_some_and(|start| start.elapsed() < TRANSITION)
    }

    pub fn new() -> Self {
        glib::Object::builder()
            .property("hexpand", true)
            .property("vexpand", true)
            .property("can-target", false)
            .build()
    }

    /// Shows `paintable`'s cover, behind its colour when `image`, blurred by `blur` of its size.
    pub fn update(&self, paintable: Option<gdk::Paintable>, image: bool, blur: f64) {
        let imp = self.imp();
        let paintable_same = match (&*imp.current_paintable.borrow(), &paintable) {
            (Some(a), Some(b)) => a == b,
            (None, None) => true,
            _ => false,
        };
        let image_changed = imp.image.replace(image) != image;
        let blur_changed = imp.blur.replace(blur) != blur;
        if paintable_same && !image_changed && !blur_changed {
            return;
        }
        *imp.current_paintable.borrow_mut() = paintable.clone();
        let texture = paintable.and_then(|p| p.current_image().downcast::<gdk::Texture>().ok());
        if *imp.current_source.borrow() != texture {
            *imp.current_source.borrow_mut() = texture.clone();
            let bg_texture = texture.clone();
            let color = texture.as_ref().map_or([0.0; 3], |texture| {
                let mut downloader = gdk::TextureDownloader::new(texture);
                downloader.set_format(gdk::MemoryFormat::R8g8b8a8);
                let (bytes, stride) = downloader.download_bytes();
                let (tw, th) = (texture.width() as usize, texture.height() as usize);
                let samples = (0..th).step_by((th / 40).max(1)).flat_map(|y|
                    (0..tw).step_by((tw / 40).max(1)).map(move |x| y * stride + x * 4));
                dominant_color(samples.filter_map(|offset| {
                    let pixel = bytes.get(offset..offset+4)?;
                    Some([pixel[0], pixel[1], pixel[2], pixel[3]])
                }))
            });

            let target = imp.target_color.get();
            let color_distance = (color[0] - target[0]).abs()
                + (color[1] - target[1]).abs()
                + (color[2] - target[2]).abs();

            let fading = imp
                .start_time
                .get()
                .is_some_and(|start| start.elapsed() < TRANSITION);
            let animate = self.settings().is_gtk_enable_animations()
                && super::widget_can_render(self);
            if fading && animate {
                // A cover that comes during a crossfade, such as the full one after its
                // preview, is what it fades to; the one leaving goes on leaving.
                imp.target_color.set(color);
                *imp.current_texture.borrow_mut() = bg_texture;
            } else if !animate || imp.current_texture.borrow().is_none() || color_distance < 0.03 {
                // The first cover, or the same one again, shows at once.
                imp.previous_color.set(color);
                imp.current_color.set(color);
                imp.target_color.set(color);
                *imp.current_texture.borrow_mut() = bg_texture;
                imp.previous_texture.borrow_mut().take();
                imp.start_time.set(None);
                if let Some(tick) = imp.tick_id.borrow_mut().take() {
                    tick.remove();
                }
            } else {
                imp.previous_color.set(self.shown_color());
                *imp.previous_texture.borrow_mut() = imp.current_texture.borrow().clone();
                imp.target_color.set(color);
                *imp.current_texture.borrow_mut() = bg_texture;
                imp.start_time.set(Some(Instant::now()));
                self.ensure_tick();
            }
        }
        imp.image.set(image);
        self.queue_draw();
    }

    fn ensure_tick(&self) {
        let imp = self.imp();
        if imp.tick_id.borrow().is_none() {
            // Ends by time, since an unmapped background never snapshots.
            let tick = self.add_tick_callback(|widget, _frame_clock| {
                let imp = widget.imp();
                if let Some(start) = imp.start_time.get() {
                    if super::widget_can_render(widget)
                        && widget.settings().is_gtk_enable_animations()
                        && start.elapsed() < TRANSITION
                    {
                        widget.queue_draw();
                        return glib::ControlFlow::Continue;
                    }
                    imp.start_time.set(None);
                    imp.previous_texture.borrow_mut().take();
                    imp.previous_color.set(imp.target_color.get());
                    imp.current_color.set(imp.target_color.get());
                    if super::widget_can_render(widget) {
                        widget.queue_draw();
                    }
                }
                *imp.tick_id.borrow_mut() = None;
                glib::ControlFlow::Break
            });
            *imp.tick_id.borrow_mut() = Some(tick);
        }
    }
}


// Hue bins select a representative saturated color instead of averaging contrasting hues
// into muddy grey. Transparent, almost black, and almost white samples have little weight.
fn dominant_color(pixels: impl IntoIterator<Item=[u8;4]>) -> [f32;3] {
    let mut bins = [(0.0f32, [0.0f32;3]); 24];
    let mut neutral = [0.0f32;3];
    let mut total = 0.0f32;
    for [r,g,b,a] in pixels {
        let [r,g,b] = [r,g,b].map(|v| f32::from(v) / 255.0);
        let alpha = f32::from(a) / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let chroma = max-min;
        for (sum, channel) in neutral.iter_mut().zip([r,g,b]) { *sum += channel*alpha; }
        total += alpha;
        if chroma < 0.07 || max < 0.09 { continue; }
        let hue = if max == r { (g-b)/chroma }
            else if max == g { (b-r)/chroma+2.0 }
            else { (r-g)/chroma+4.0 };
        let bin = ((hue.rem_euclid(6.0)*4.0).floor() as usize).min(23);
        let weight = alpha*chroma*max.sqrt();
        bins[bin].0 += weight;
        for (sum, channel) in bins[bin].1.iter_mut().zip([r,g,b]) { *sum += channel*weight; }
    }
    let &(weight, sum) = bins.iter().max_by(|a,b| a.0.total_cmp(&b.0)).unwrap();
    let color = if weight > total*0.025 && weight > 0.0 { sum.map(|c| c/weight) }
        else if total > 0.0 { neutral.map(|c| c/total) }
        else { [0.70,0.74,0.80] };
    // Keep very dark monochrome artwork visible in the logo and controls.
    let max = color.into_iter().fold(0.0f32, f32::max);
    if max < 0.25 { color.map(|c| c + (0.25-max)) } else { color }
}

#[cfg(test)]
mod freequency_tests {
    use super::dominant_color;
    #[test]
    fn saturated_artwork_beats_a_black_background() {
        let color = dominant_color(std::iter::repeat_n([0,0,0,255], 60)
            .chain(std::iter::repeat_n([210,20,36,255], 40)));
        assert!(color[0] > 0.75 && color[1] < 0.15 && color[2] < 0.2);
    }
    #[test]
    fn transparent_pixels_do_not_tint_the_accent() {
        let color = dominant_color([[255,0,0,0], [30,140,240,255]]);
        assert!(color[2] > color[1] && color[1] > color[0]);
    }
}
