//! FREEQUENCY's vinyl view. It reads the existing transport and spectrum: no second player.
use gtk::{cairo, glib, graphene, prelude::*, subclass::prelude::*};
use std::{cell::{Cell, OnceCell}, f64::consts::TAU, rc::{Rc, Weak}};

fn freequency_vinyl_elapsed(last: Option<i64>, now: i64) -> f64 {
    last.map_or(0.0, |last| (now.saturating_sub(last).max(0) as f64) / 1_000_000.0)
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Vinyl {
        pub player: OnceCell<Weak<super::super::PlayerUi>>,
        pub angle: Cell<f64>,
        pub last: Cell<Option<i64>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Vinyl {
        const NAME: &'static str = "FreequencyVinyl";
        type Type = super::Vinyl;
        type ParentType = gtk::Widget;
    }
    impl ObjectImpl for Vinyl {}
    impl WidgetImpl for Vinyl {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            let Some(player) = self.player.get().and_then(Weak::upgrade) else { return };
            let size = widget.width().min(widget.height()) as f32;
            if size < 1.0 { return; }
            let x = (widget.width() as f32 - size) / 2.0;
            let y = (widget.height() as f32 - size) / 2.0;
            let (progress, current) = player.selected_playback().as_deref().map_or((0.0, false), |p| {
                let tr = &p.transport;
                let progress = if tr.duration_millis == 0 { 0.0 } else {
                    (tr.position_millis as f64 / tr.duration_millis as f64).clamp(0.0, 1.0)
                };
                (progress, tr.current.is_some())
            });
            let color = player.freequency_highlight();
            let color = color.map(f64::from);
            snapshot.save();
            snapshot.translate(&graphene::Point::new(x, y));
            snapshot.scale(size / 1000.0, size / 1000.0);

            // Draw the plinth, platter, grooves and a real spectrum on a fixed coordinate system.
            let cr = snapshot.append_cairo(&graphene::Rect::new(0.0, 0.0, 1000.0, 1000.0));
            record(&cr, color, self.angle.get(), &player.views.visualizer.levels.borrow());
            drop(cr);

            // Clip the currently loaded album cover into the label and rotate it with the disc.
            let cover = &player.views.fullscreen_player.cover;
            if current {
                if let Some(artwork) = cover.loaded_paintable() {
                    snapshot.save();
                    snapshot.translate(&graphene::Point::new(455.0, 500.0));
                    snapshot.rotate(self.angle.get().to_degrees() as f32);
                    snapshot.translate(&graphene::Point::new(-115.0, -115.0));
                    let bounds = graphene::Rect::new(0.0, 0.0, 230.0, 230.0);
                    snapshot.push_rounded_clip(&gtk::gsk::RoundedRect::from_rect(bounds, 115.0));
                    // Preserve aspect ratio, cropping to the round label.
                    let ratio = artwork.intrinsic_aspect_ratio();
                    if ratio.is_finite() && ratio > 0.0 {
                        let w = 230.0 * ratio.max(1.0);
                        let h = 230.0 / ratio.min(1.0);
                        snapshot.translate(&graphene::Point::new(((230.0-w)/2.0) as f32, ((230.0-h)/2.0) as f32));
                        artwork.snapshot(snapshot, w, h);
                    } else {
                        artwork.snapshot(snapshot, 230.0, 230.0);
                    }
                    snapshot.pop();
                    snapshot.restore();
                }
            }
            let cr = snapshot.append_cairo(&graphene::Rect::new(0.0, 0.0, 1000.0, 1000.0));
            arm(&cr, color, current.then_some(progress));
            drop(cr);
            snapshot.restore();
        }
    }
}
glib::wrapper! {
    pub struct Vinyl(ObjectSubclass<imp::Vinyl>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Vinyl {
    pub fn new() -> Self {
        let widget: Self = glib::Object::new();
        widget.set_halign(gtk::Align::Center);
        widget.set_valign(gtk::Align::Center);
        widget.set_visible(false);
        widget.set_can_target(false);
        widget.update_property(&[gtk::accessible::Property::Label("Vinyl Experience")]);
        widget
    }
    pub fn connect_player(&self, player: &Rc<super::PlayerUi>) {
        let _ = self.imp().player.set(Rc::downgrade(player));
        // Do not carry old frame times across hidden/minimized intervals.
        self.connect_map(|widget| widget.imp().last.set(None));
        self.connect_unmap(|widget| widget.imp().last.set(None));
        self.add_tick_callback(|widget, clock| {
            let imp = widget.imp();
            if !super::widget_can_render(widget) {
                imp.last.set(None);
                return glib::ControlFlow::Continue;
            }
            let now = clock.frame_time();
            // Preserve the configured speed even if the frame clock misses a frame.
            let dt = freequency_vinyl_elapsed(imp.last.replace(Some(now)), now);
            if let Some(player) = imp.player.get().and_then(Weak::upgrade) {
                let playing = player.selected_playback().is_some_and(|p|
                    p.transport.effective_state() == playback::TransportStatus::Playing);
                if playing && widget.settings().is_gtk_enable_animations() {
                    imp.angle.set((imp.angle.get() + dt * TAU * (33.333 / 60.0)) % TAU);
                }
                widget.queue_draw();
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }
}

fn circle(cr: &cairo::Context, x: f64, y: f64, radius: f64, rgb: [f64; 3]) {
    cr.new_path();
    cr.arc(x, y, radius, 0.0, TAU);
    cr.set_source_rgb(rgb[0], rgb[1], rgb[2]);
    let _ = cr.fill();
}
fn stroke_circle(cr: &cairo::Context, x: f64, y: f64, radius: f64, width: f64, rgba: [f64; 4]) {
    cr.new_path();
    cr.arc(x, y, radius, 0.0, TAU);
    cr.set_line_width(width);
    cr.set_source_rgba(rgba[0], rgba[1], rgba[2], rgba[3]);
    let _ = cr.stroke();
}
fn record(cr: &cairo::Context, [r,g,b]: [f64;3], angle: f64, levels: &[f64]) {
    let (x,y) = (455.0,500.0);
    let glow = cairo::RadialGradient::new(x,y,260.0,x,y,475.0);
    glow.add_color_stop_rgba(0.0,r,g,b,0.14);
    glow.add_color_stop_rgba(0.78,r,g,b,0.10);
    glow.add_color_stop_rgba(1.0,r,g,b,0.0);
    let _ = cr.set_source(&glow);
    let _ = cr.paint();
    // Actual analysis levels, no synthetic audio spectrum.
    for i in 0..120 {
        let a = i as f64 * TAU/120.0;
        let level = if levels.is_empty() { 0.0 } else { levels[i*levels.len()/120].clamp(0.0,1.0) };
        let start = 394.0;
        let end = start + 4.0 + 42.0*level;
        cr.move_to(x+a.cos()*start,y+a.sin()*start);
        cr.line_to(x+a.cos()*end,y+a.sin()*end);
        cr.set_source_rgba(r,g,b,0.28+level*0.65);
        cr.set_line_width(3.0);
        let _ = cr.stroke();
    }
    circle(cr,x,y,377.0,[0.045,0.047,0.050]);
    stroke_circle(cr,x,y,374.0,5.0,[0.48,0.50,0.52,0.95]);
    // Stroboscopic dots on the edge travel with the platter.
    for i in 0..144 {
        let a = i as f64*TAU/144.0 + angle;
        circle(cr,x+a.cos()*363.0,y+a.sin()*363.0,2.4,[0.47,0.49,0.51]);
    }
    circle(cr,x,y,351.0,[0.035,0.036,0.039]);
    for i in 0..72 {
        let rad = 125.0+i as f64*3.03;
        stroke_circle(cr,x,y,rad,0.8,[0.49,0.50,0.52,if i%7==0 {0.24} else {0.08}]);
    }
    // Reflections on the vinyl surface; the spindle and arm are drawn afterwards.
    cr.new_path();
    cr.arc(x,y,349.0,0.0,TAU);
    cr.arc_negative(x,y,116.0,TAU,0.0);
    let reflection = cairo::LinearGradient::new(x-350.0,y-200.0,x+350.0,y+200.0);
    for (p,a) in [(0.0,0.0),(0.26,0.02),(0.38,0.18),(0.50,0.0),(0.72,0.14),(1.0,0.0)] {
        reflection.add_color_stop_rgba(p,0.82,0.85,0.90,a);
    }
    let _ = cr.set_source(&reflection);
    let _ = cr.fill();
    circle(cr,x,y,116.0,[0.14,0.15,0.17]);
    stroke_circle(cr,x,y,118.0,2.0,[0.72,0.74,0.76,0.7]);
}
fn arm(cr: &cairo::Context, [r,g,b]: [f64;3], progress: Option<f64>) {
    circle(cr,455.0,500.0,7.0,[0.75,0.77,0.80]);
    circle(cr,865.0,190.0,72.0,[0.045,0.047,0.05]);
    stroke_circle(cr,865.0,190.0,68.0,3.0,[0.49,0.50,0.52,0.8]);
    circle(cr,865.0,190.0,46.0,[0.22,0.23,0.25]);
    let (sx,sy) = match progress {
        Some(p) => (455.0 + (330.0-202.0*p)*0.72, 500.0+(330.0-202.0*p)*0.694),
        None => (899.0,690.0),
    };
    cr.set_line_cap(cairo::LineCap::Round);
    for (width,shade) in [(24.0,0.08),(17.0,0.57),(6.0,0.86)] {
        cr.move_to(865.0,190.0);
        cr.curve_to(845.0,350.0,890.0,sy-125.0,sx,sy);
        cr.set_line_width(width);
        cr.set_source_rgb(shade,shade,shade*1.02);
        let _ = cr.stroke();
    }
    cr.set_line_width(23.0);
    cr.set_source_rgb(r,g,b);
    cr.move_to(sx+20.0,sy-18.0);
    cr.line_to(sx-5.0,sy+5.0);
    let _ = cr.stroke();
    circle(cr,865.0,190.0,21.0,[0.70,0.72,0.74]);
}

#[cfg(test)]
mod tests {
    use super::freequency_vinyl_elapsed;

    #[test]
    fn freequency_vinyl_elapsed_does_not_slow_on_late_frames() {
        assert_eq!(freequency_vinyl_elapsed(Some(1_000_000), 1_250_000), 0.25);
        assert_eq!(freequency_vinyl_elapsed(None, 2_000_000), 0.0);
        assert_eq!(freequency_vinyl_elapsed(Some(2_000_000), 1_000_000), 0.0);
    }
}
