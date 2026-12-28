use std::{cell::Cell, rc::Rc};

use adw::prelude::*;
use gtk::subclass::prelude::ObjectSubclassIsExt;

use crate::widgets::layout::configure_fill_width_clip;

const ROUTE_SCROLL_OWNER_CLASS: &str = "route-scroll-owner";
/// Under this width a showcase takes its small cover, band and insets.
pub const DETAIL_SHOWCASE_NARROW_WIDTH: i32 = 560;
pub const ROUTE_TOP_MARGIN: i32 = 8;
pub const PRIMARY_ROUTE_MARGIN_START: i32 = 10;
pub const PRIMARY_ROUTE_MARGIN_END: i32 = 10;
pub const PRIMARY_ROUTE_HORIZONTAL_INSET: i32 =
    PRIMARY_ROUTE_MARGIN_START + PRIMARY_ROUTE_MARGIN_END;

crate::composite_box!(
    pub RoutePlaceholderView,
    route_placeholder_view_imp,
    "RufinRoutePlaceholderView",
    "/app/rufin/rufin/ui/routes/placeholder.ui",
    {
        heading: gtk::Label,
        body: gtk::Label,
    }
);

pub fn detail_route_inner_width_for_viewport(viewport_width: i32, horizontal_inset: i32) -> i32 {
    viewport_width
        .saturating_sub(horizontal_inset)
        .saturating_sub(PRIMARY_ROUTE_MARGIN_END)
        .max(1)
}

/// A showcase cover's side at `width`: never narrower than a grid's cover when narrow,
/// growing to 224 px from [`DETAIL_SHOWCASE_NARROW_WIDTH`].
pub fn detail_showcase_cover_size(width: i32) -> i32 {
    if width < DETAIL_SHOWCASE_NARROW_WIDTH {
        ((width - 32) * 3 / 10).clamp(
            crate::widgets::library_fields::COLLECTION_GRID_MIN_CARD_WIDTH,
            150,
        )
    } else {
        164 + (width - DETAIL_SHOWCASE_NARROW_WIDTH).min(200) * 60 / 200
    }
}

pub fn home_album_content_width_for(width: i32) -> i32 {
    (width.max(1) - PRIMARY_ROUTE_HORIZONTAL_INSET).max(1)
}

pub fn mark_route_scroll_owner(scroller: &gtk::ScrolledWindow) {
    scroller.add_css_class(ROUTE_SCROLL_OWNER_CLASS);
}

pub fn primary_route_scroll_adjustment(root: &gtk::Widget) -> Option<gtk::Adjustment> {
    let mut pending = vec![root.clone()];
    while let Some(widget) = pending.pop() {
        if let Some(scroller) = widget.downcast_ref::<gtk::ScrolledWindow>()
            && scroller.has_css_class(ROUTE_SCROLL_OWNER_CLASS)
        {
            return Some(scroller.vadjustment());
        }

        let mut children = Vec::new();
        let mut child = widget.first_child();
        while let Some(current) = child {
            child = current.next_sibling();
            children.push(current);
        }
        pending.extend(children.into_iter().rev());
    }
    None
}

/// Keep the route's own native list/grid scroll model intact. The outer
/// boundary supplies the extra scrollable tail for the overlaid desktop dock.
pub(crate) struct RouteBoundary {
    pub(crate) scroller: gtk::ScrolledWindow,
    view: gtk::Widget,
    tail: gtk::Box,
    original_height: i32,
    viewport_height: Cell<i32>,
    clearance: Cell<i32>,
    pending: Cell<bool>,
}

impl RouteBoundary {
    pub(crate) fn set_viewport_height(self: &Rc<Self>, height: i32) {
        if self.viewport_height.replace(height) != height && self.clearance.get() > 0 {
            self.schedule_tail();
        }
    }

    pub(crate) fn set_dock_clearance(self: &Rc<Self>, clearance: i32) {
        if self.clearance.replace(clearance) != clearance {
            self.schedule_tail();
        }
    }

    fn schedule_tail(self: &Rc<Self>) {
        if self.pending.replace(true) {
            return;
        }
        // Apply once outside GTK allocation; a resize drag can replace the
        // pending geometry without adding callbacks or rebuilding the route.
        let weak = Rc::downgrade(self);
        gtk::glib::idle_add_local_once(move || {
            let Some(boundary) = weak.upgrade() else {
                return;
            };
            boundary.pending.set(false);
            let clearance = boundary.clearance.get();
            let height = dock_route_height_request(
                boundary.original_height,
                boundary.viewport_height.get(),
                clearance,
            );
            if boundary.view.height_request() != height {
                boundary.view.set_height_request(height);
            }
            boundary.tail.set_height_request(clearance);
            boundary.tail.set_visible(clearance > 0);
        });
    }
}

fn dock_route_height_request(original: i32, viewport: i32, clearance: i32) -> i32 {
    if clearance > 0 && viewport > 1 {
        original.max(viewport)
    } else {
        original
    }
}

pub(crate) fn route_boundary(view: gtk::Widget) -> Rc<RouteBoundary> {
    let scroller = gtk::ScrolledWindow::new();
    // Oversized route headers must scroll instead of raising the window's minimum height.
    configure_fill_width_clip(&scroller, gtk::PolicyType::Automatic);
    scroller.set_propagate_natural_height(false);
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_hexpand(true);
    content.set_vexpand(true);
    let original_height = view.height_request();
    view.set_vexpand(true);
    let tail = gtk::Box::new(gtk::Orientation::Vertical, 0);
    tail.set_visible(false);
    tail.set_can_target(false);
    tail.set_accessible_role(gtk::AccessibleRole::Presentation);
    content.append(&view);
    content.append(&tail);
    scroller.set_child(Some(&content));
    Rc::new(RouteBoundary {
        scroller,
        view,
        tail,
        original_height,
        viewport_height: Cell::new(0),
        clearance: Cell::new(0),
        pending: Cell::new(false),
    })
}

pub fn route_scroller_widget(scroller: gtk::ScrolledWindow) -> gtk::Widget {
    let (_, vertical_policy) = scroller.policy();
    if vertical_policy != gtk::PolicyType::Never {
        mark_route_scroll_owner(&scroller);
        scroller.set_overlay_scrolling(true);
    }
    scroller.upcast()
}

pub fn detail_route_scroller(content: gtk::Widget) -> gtk::ScrolledWindow {
    let scroller = gtk::ScrolledWindow::new();
    configure_library_route_scroller(&scroller);
    scroller.set_child(Some(&content));
    scroller
}

pub fn detail_route_wrapper(spacing: i32) -> gtk::Box {
    let wrapper = gtk::Box::new(gtk::Orientation::Vertical, spacing);
    wrapper.add_css_class("route-content");
    wrapper.set_hexpand(true);
    wrapper.set_halign(gtk::Align::Fill);
    wrapper.set_width_request(1);
    wrapper.set_vexpand(true);
    wrapper
}

pub fn placeholder_view(title: &str, body: &str) -> gtk::Widget {
    let view = RoutePlaceholderView::new();
    view.imp().heading.set_label(&localization::tr(title));
    view.imp().body.set_label(&localization::tr(body));
    view.upcast()
}

pub fn route_empty_view(body: &str) -> gtk::Widget {
    let view = RoutePlaceholderView::new();
    view.imp().heading.set_visible(false);
    view.imp().body.set_label(&localization::tr(body));
    view.upcast()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_dock_route_tail_preserves_the_full_viewport_and_restores_height() {
        assert_eq!(dock_route_height_request(-1, 700, 150), 700);
        assert_eq!(dock_route_height_request(900, 700, 150), 900);
        assert_eq!(dock_route_height_request(-1, 0, 150), -1);
        assert_eq!(dock_route_height_request(-1, 700, 0), -1);
        assert_eq!(dock_route_height_request(220, 700, 0), 220);
    }

    #[test]
    fn detail_inner_width_comes_from_the_route_viewport() {
        assert_eq!(
            detail_route_inner_width_for_viewport(900, PRIMARY_ROUTE_MARGIN_START),
            880
        );
        assert_eq!(
            detail_route_inner_width_for_viewport(8, PRIMARY_ROUTE_MARGIN_START),
            1
        );
    }
}

pub fn configure_library_route_scroller(scroller: &gtk::ScrolledWindow) {
    scroller.add_css_class("library-route-scroller");
    scroller.add_css_class("route-scroll-owner");
    configure_fill_width_clip(scroller, gtk::PolicyType::Automatic);
    scroller.set_propagate_natural_height(false);
    scroller.set_overlay_scrolling(true);
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
}
