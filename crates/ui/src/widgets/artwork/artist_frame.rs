//! Artist-only presentation of an existing artwork texture. Do not decode, copy
//! or mutate pixels, and do not change the source tile's animation visibility.
use gtk::{gdk, glib, graphene, prelude::*, subclass::prelude::*};
use rufin_core::settings::app::{ArtistMediaFit, ArtistMediaFraming};
use std::cell::Cell;

fn framed_rect(width: f32, height: f32, ratio: f32, contain: bool, framing: ArtistMediaFraming)
    -> (f32, f32, f32, f32)
{
    let fit = if contain { (width / ratio).min(height) } else { (width / ratio).max(height) };
    let h = fit * f32::from(framing.zoom) / 100.0;
    let w = h * ratio;
    // A normalized anchor aligns either edge at +/-100; zero is centered.
    let x = (width - w) * (f32::from(framing.horizontal) + 100.0) / 200.0;
    let y = (height - h) * (f32::from(framing.vertical) + 100.0) / 200.0;
    (x, y, w, h)
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct ArtistFrame {
        pub source: glib::WeakRef<gtk::Picture>,
        pub framing: Cell<Option<ArtistMediaFraming>>,
        pub base_opacity: Cell<f64>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ArtistFrame {
        const NAME: &'static str = "FreequencyArtistFrame";
        type Type = super::ArtistFrame;
        type ParentType = gtk::Widget;
    }
    impl ObjectImpl for ArtistFrame {}
    impl WidgetImpl for ArtistFrame {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let Some(framing) = self.framing.get() else { return };
            let Some(source) = self.source.upgrade() else { return };
            let Some(paintable) = source.paintable() else { return };
            let obj = self.obj();
            let (width, height) = (obj.width() as f32, obj.height() as f32);
            if width <= 0.0 || height <= 0.0 || framing.opacity == 0 { return; }
            let ratio = paintable.intrinsic_aspect_ratio() as f32;
            let ratio = if ratio.is_finite() && ratio > 0.0 { ratio } else { width / height };
            let contain = match framing.fit {
                ArtistMediaFit::FollowDefault => source.content_fit() == gtk::ContentFit::Contain,
                ArtistMediaFit::Fill => false,
                ArtistMediaFit::Contain => true,
            };
            let (x, y, w, h) = framed_rect(width, height, ratio, contain, framing);
            let bounds = graphene::Rect::new(0.0, 0.0, width, height);
            snapshot.push_clip(&bounds);
            if framing.blur > 0 { snapshot.push_blur(f64::from(framing.blur)); }
            if let Some(texture) = paintable.downcast_ref::<gdk::Texture>() {
                snapshot.append_texture(texture, &graphene::Rect::new(x, y, w, h));
            } else {
                snapshot.save();
                snapshot.translate(&graphene::Point::new(x, y));
                paintable.snapshot(snapshot, f64::from(w), f64::from(h));
                snapshot.restore();
            }
            if framing.blur > 0 { snapshot.pop(); }
            snapshot.pop();
        }
    }
}

glib::wrapper! {
    pub struct ArtistFrame(ObjectSubclass<imp::ArtistFrame>)
        @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl ArtistFrame {
    pub(crate) fn attach(overlay: &gtk::Overlay, source: &gtk::Picture) -> Self {
        let frame: Self = glib::Object::new();
        frame.set_can_target(false);
        frame.set_accessible_role(gtk::AccessibleRole::Presentation);
        frame.set_hexpand(true);
        frame.set_vexpand(true);
        frame.set_halign(gtk::Align::Fill);
        frame.set_valign(gtk::Align::Fill);
        frame.set_visible(false);
        frame.imp().source.set(Some(source));
        frame.imp().base_opacity.set(source.opacity());
        overlay.add_overlay(&frame);
        overlay.set_measure_overlay(&frame, false);
        overlay.set_clip_overlay(&frame, true);
        let weak = frame.downgrade();
        source.connect_paintable_notify(move |_| {
            if let Some(frame) = weak.upgrade().filter(|frame| frame.is_mapped()) { frame.queue_draw(); }
        });
        let weak = frame.downgrade();
        source.connect_visible_notify(move |source| {
            if let Some(frame) = weak.upgrade() {
                frame.set_visible(source.is_visible() && frame.active());
            }
        });
        let weak = frame.downgrade();
        source.connect_content_fit_notify(move |_| {
            if let Some(frame) = weak.upgrade().filter(|frame| frame.is_mapped()) { frame.queue_draw(); }
        });
        frame
    }

    pub(crate) fn active(&self) -> bool { self.imp().framing.get().is_some() }

    pub(crate) fn set_framing(&self, framing: ArtistMediaFraming) {
        let framing = framing.normalized();
        let custom = (framing != ArtistMediaFraming::default()).then_some(framing);
        if self.imp().framing.replace(custom) == custom { return; }
        let Some(source) = self.imp().source.upgrade() else { return };
        let base = self.imp().base_opacity.get();
        // A hidden (opacity-zero) source stays mapped for the shared animation
        // service. The frame watches that same picture, not another decoder.
        source.set_opacity(if custom.is_some() { 0.0 } else { base });
        self.set_opacity(base * f64::from(framing.opacity) / 100.0);
        self.set_visible(source.is_visible() && custom.is_some());
        self.queue_draw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_artist_media_framing_geometry_fill_contain_zoom_edges() {
        let base = ArtistMediaFraming::default();
        assert_eq!(framed_rect(100.0, 100.0, 2.0, false, base), (-50.0, 0.0, 200.0, 100.0));
        assert_eq!(framed_rect(100.0, 100.0, 2.0, true, base), (0.0, 25.0, 100.0, 50.0));
        let zoom = ArtistMediaFraming { zoom: 200, horizontal: 100, vertical: -100, ..base };
        assert_eq!(framed_rect(100.0, 100.0, 2.0, false, zoom), (-300.0, 0.0, 400.0, 200.0));
    }
}
