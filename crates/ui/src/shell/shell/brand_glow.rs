//! Lightweight illumination drawn from the real FREEQUENCY mark's alpha channel.
//! No recolouring of the artwork, no separate ring, no per-frame image decoding.
use std::{cell::{Cell, RefCell}, rc::Rc};
use adw::prelude::*;
use gtk::{cairo, gio, glib};

use super::Shell;

const SIZE: usize = 166;
const LOGO_SIZE: usize = 144; // navigation.ui GtkImage
const MARGIN: usize = (SIZE - LOGO_SIZE) / 2;
const RADIUS: usize = 8;
const ICON_RESOURCE: &str =
    "/app/rufin/rufin/icons/hicolor/512x512/apps/local.freequency.player.png";

struct Glow {
    halo: cairo::ImageSurface,
    edge: cairo::ImageSurface,
}

/// Convolve a small binary silhouette into two *exterior* distance masks.
fn masks(occupied: &[bool], size: usize) -> (Vec<u8>, Vec<u8>) {
    let mut halo = vec![0; size * size];
    let mut edge = vec![0; size * size];
    let radius = RADIUS as i32;
    let mut offsets: Vec<_> = (-radius..=radius).flat_map(|y|
        (-radius..=radius).map(move |x| (x*x + y*y, x, y)))
        .filter(|(distance, _, _)| *distance <= radius*radius)
        .collect();
    offsets.sort_unstable_by_key(|offset| offset.0);
    for y in 0..size {
        for x in 0..size {
            let index = y*size + x;
            if occupied[index] { continue; }
            let nearest = offsets.iter().find(|&&(_, dx, dy)| {
                let (px, py) = (x as i32 + dx, y as i32 + dy);
                px >= 0 && py >= 0 && px < size as i32 && py < size as i32
                    && occupied[py as usize*size + px as usize]
            });
            if let Some(&(distance, _, _)) = nearest {
                let d = (distance as f32).sqrt();
                halo[index] = ((1.0 - d / RADIUS as f32).max(0.0).powi(2) * 175.0) as u8;
                edge[index] = ((1.0 - (d - 1.0) / 1.9).clamp(0.0, 1.0) * 235.0) as u8;
            }
        }
    }
    (halo, edge)
}

fn surface(mask: Vec<u8>) -> Option<cairo::ImageSurface> {
    let stride = cairo::Format::A8.stride_for_width(SIZE as u32).ok()?;
    let mut bytes = vec![0u8; SIZE * stride as usize];
    for y in 0..SIZE {
        bytes[y*stride as usize..y*stride as usize + SIZE]
            .copy_from_slice(&mask[y*SIZE..(y+1)*SIZE]);
    }
    cairo::ImageSurface::create_for_data(
        bytes, cairo::Format::A8, SIZE as i32, SIZE as i32, stride).ok()
}

impl Glow {
    fn load() -> Option<Self> {
        let bytes = gio::resources_lookup_data(ICON_RESOURCE, gio::ResourceLookupFlags::NONE).ok()?;
        let texture = gtk::gdk::Texture::from_bytes(&bytes).ok()?;
        let mut downloader = gtk::gdk::TextureDownloader::new(&texture);
        downloader.set_format(gtk::gdk::MemoryFormat::R8g8b8a8);
        let (pixels, stride) = downloader.download_bytes();
        let (w, h) = (texture.width() as usize, texture.height() as usize);
        // Match the GtkImage's logical LOGO_SIZE footprint. Alpha threshold leaves
        // the faint translucent background/shadow out of the contour.
        let mut occupied = vec![false; SIZE*SIZE];
        for y in 0..LOGO_SIZE {
            for x in 0..LOGO_SIZE {
                let py = (y*h + h/2)/LOGO_SIZE;
                let px = (x*w + w/2)/LOGO_SIZE;
                occupied[(y+MARGIN)*SIZE + x+MARGIN] =
                    pixels.get(py*stride + px*4 + 3).is_some_and(|alpha| *alpha >= 96);
            }
        }
        let (halo, edge) = masks(&occupied, SIZE);
        Some(Self { halo: surface(halo)?, edge: surface(edge)? })
    }

    fn draw(&self, cr: &cairo::Context, width: i32, height: i32, color: [f32; 3],
        strength: f64, phase: Option<f64>) {
        let [r,g,b] = color.map(f64::from);
        let x = (f64::from(width) - SIZE as f64)/2.0;
        let y = (f64::from(height) - SIZE as f64)/2.0;
        cr.set_source_rgba(r, g, b, 0.8 * strength);
        let _ = cr.mask_surface(&self.halo, x, y);
        // The moving highlight is a gradient MASKED by the original silhouette,
        // rather than a circular path. Only the contour can emit light.
        if let Some(phase) = phase {
            let center_x = f64::from(width)/2.0;
            let center_y = f64::from(height)/2.0;
            let reach = LOGO_SIZE as f64 / 2.0 + 2.0;
            let (dx,dy) = (phase.cos()*reach, phase.sin()*reach);
            let gradient = cairo::LinearGradient::new(
                center_x-dx, center_y-dy, center_x+dx, center_y+dy);
            gradient.add_color_stop_rgba(0.0, r,g,b, 0.18*strength);
            gradient.add_color_stop_rgba(0.45, r,g,b, 0.32*strength);
            gradient.add_color_stop_rgba(0.85, r,g,b, strength);
            gradient.add_color_stop_rgba(1.0, r,g,b, 0.75*strength);
            if cr.set_source(&gradient).is_ok() {
                let _ = cr.mask_surface(&self.edge, x, y);
            }
        } else {
            cr.set_source_rgba(r,g,b, 0.74*strength);
            let _ = cr.mask_surface(&self.edge, x, y);
        }
    }
}

// Hover only brightens the already enabled contour, within its normal limit.
fn hover_strength(strength: f64, hovered: bool) -> f64 {
    if hovered { (strength * 1.12).min(1.0) } else { strength }
}

pub(super) fn install(shell: &Rc<Shell>, area: &gtk::DrawingArea) {
    let glow = Glow::load();
    let available = glow.is_some();
    let weak = Rc::downgrade(shell);
    area.set_draw_func(move |area, cr, width, height| {
        let (Some(shell), Some(glow)) = (weak.upgrade(), glow.as_ref()) else { return };
        let settings = shell.settings.current.borrow();
        if !settings.appearance.freequency_neon || adw::StyleManager::default().is_high_contrast() {
            return;
        }
        let animated = settings.appearance.freequency_neon_animated
            && area.settings().is_gtk_enable_animations();
        let hovered = shell.navigation_view.recognition_brand_button.state_flags()
            .contains(gtk::StateFlags::PRELIGHT);
        let strength = hover_strength(
            settings.appearance.freequency_intensity.glow_strength(), hovered,
        );
        drop(settings);
        let phase = animated.then(|| area.frame_clock().map_or(0, |c| c.frame_time())
            as f64 / 1e6 * 1.4);
        glow.draw(cr, width, height, shell.player_ui.freequency_highlight(), strength, phase);
    });

    // A static or disabled glow has no tick callback at all. GTK's frame
    // clock renders animated glow only while mapped; avoid redraws minimized.
    let tick = Rc::new(RefCell::new(None::<gtk::TickCallbackId>));
    let sync = {
        let tick = Rc::clone(&tick);
        let weak = Rc::downgrade(shell);
        let area = area.downgrade();
        Rc::new(move |enabled: bool| {
            let (Some(shell), Some(area)) = (weak.upgrade(), area.upgrade()) else { return };
            let animated = available && area.is_mapped() && enabled
                && area.settings().is_gtk_enable_animations()
                && !adw::StyleManager::default().is_high_contrast();
            if animated && tick.borrow().is_none() {
                let weak = Rc::downgrade(&shell);
                let last_frame = Cell::new(0i64);
                let id = area.add_tick_callback(move |area, clock| {
                    let Some(shell) = weak.upgrade() else { return glib::ControlFlow::Break };
                    if crate::player::window_can_render(&shell.chrome.window)
                        && clock.frame_time() - last_frame.get() >= 33_333
                    {
                        last_frame.set(clock.frame_time());
                        area.queue_draw();
                    }
                    glib::ControlFlow::Continue
                });
                tick.replace(Some(id));
            } else if !animated && let Some(id) = tick.borrow_mut().take() {
                id.remove();
            }
            area.queue_draw();
        })
    };
    let current = {
        let weak = Rc::downgrade(shell);
        let sync = Rc::clone(&sync);
        Rc::new(move || {
            if let Some(shell) = weak.upgrade() {
                let settings = shell.settings.current.borrow();
                let enabled = settings.appearance.freequency_neon
                    && settings.appearance.freequency_neon_animated;
                drop(settings);
                sync(enabled);
            }
        })
    };
    let on_map = Rc::clone(&current);
    area.connect_map(move |_| on_map());
    area.connect_unmap(move |_| {
        if let Some(id) = tick.borrow_mut().take() { id.remove(); }
    });
    shell.settings.refresh_while_mapped(area, move |settings| sync(
        settings.appearance.freequency_neon && settings.appearance.freequency_neon_animated));
    let animation = Rc::clone(&current);
    area.settings().connect_gtk_enable_animations_notify(move |_| animation());
    adw::StyleManager::default().connect_high_contrast_notify(move |_| current());

}

#[cfg(test)]
mod tests {
    #[test]
    fn freequency_brand_hover_strength_is_bounded_and_reversible() {
        for base in [0.40, 0.72, 1.0] {
            let hovered = super::hover_strength(base, true);
            assert!(hovered >= base && hovered <= 1.0);
            assert_eq!(super::hover_strength(base, false), base);
        }
    }

    #[test]
    fn glow_follows_shape_without_filling_logo() {
        let size = 24;
        let mut shape = vec![false; size * size];
        let center = 12 * size + 12;
        shape[center] = true;
        let (halo, edge) = super::masks(&shape, size);
        assert_eq!(halo[center], 0);
        assert_eq!(edge[center], 0);
        assert!(halo[center + 1] > halo[center + 4]);
        assert!(edge[center + 1] > 0);
        assert_eq!(edge[0], 0);
        assert_eq!(halo[0], 0);
    }
}
