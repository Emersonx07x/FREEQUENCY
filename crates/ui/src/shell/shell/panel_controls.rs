//! Sidebar-owned controls in library mode. The edge tabs are overlays, not layout columns:
//! hiding a sidebar makes all of its width available to the page.
use std::{cell::Cell, rc::Rc};

use adw::prelude::*;
use localization::tr;
use rufin_core::settings::{LayoutSettings, LeftSidebarMode, RightSidebarMode};

use crate::widgets::interactions::{ContextMenuSurface, install_control_context_menu};

use super::{
    Shell,
    layout::{ActiveLayoutProfile, ResolvedLeftSidebarMode, resolve_layout},
};

pub(super) struct PanelControls {
    left_header: gtk::Button,
    right_header: gtk::Button,
    left_tab: gtk::Button,
    right_tab: gtk::Button,
    right_frame: gtk::Box,
    right_rail: gtk::Box,
    right_rail_header: gtk::Button,
    right_mode: Cell<RightSidebarMode>,
}

impl PanelControls {
    pub(super) fn new(
        shell_layout: &gtk::Overlay,
        right_split: &gtk::Paned,
        right_slot: &gtk::ScrolledWindow,
    ) -> Self {
        let left_header = header_button(gtk::Align::Start, "freequency-panel-collapse-left-symbolic");
        let right_header = header_button(gtk::Align::End, "freequency-panel-collapse-right-symbolic");
        right_header.add_css_class("freequency-panel-over-art");
        set_label(&left_header, &tr("Collapse left sidebar"));
        set_label(&right_header, &tr("Collapse sidebar"));

        let left_tab = edge_tab(gtk::Align::Start, "freequency-panel-expand-left-symbolic");
        let right_tab = edge_tab(gtk::Align::End, "freequency-panel-expand-right-symbolic");
        set_label(&left_tab, &tr("Show left sidebar"));
        set_label(&right_tab, &tr("Show right sidebar"));
        for tab in [&left_tab, &right_tab] {
            shell_layout.add_overlay(tab);
            shell_layout.set_measure_overlay(tab, false);
            shell_layout.set_clip_overlay(tab, true);
        }

        // The right panel owns the button inside its first visible module.
        // Keep only the frame here so the edge tab still controls its visibility.
        right_split.set_end_child(None::<&gtk::Widget>);
        let right_frame = gtk::Box::new(gtk::Orientation::Vertical, 4);
        right_frame.set_overflow(gtk::Overflow::Hidden);
        right_frame.append(right_slot);
        // Compact is a real, width-reserving rail, not the hidden recovery tab.
        // Its controls invoke existing actions; it owns no media, queue or DSP state.
        let right_rail = gtk::Box::new(gtk::Orientation::Vertical, 4);
        right_rail.set_size_request(super::layout::COMPACT_RAIL_WIDTH, -1);
        right_rail.set_vexpand(true);
        right_rail.set_visible(false);
        right_rail.add_css_class("freequency-right-rail");
        let right_rail_header = header_button(gtk::Align::Center, "freequency-panel-expand-right-symbolic");
        right_rail_header.set_margin_top(1);
        set_label(&right_rail_header, &tr("Expand sidebar"));
        right_rail.append(&right_rail_header);
        for (icon, label, action) in [
            ("rufin-rich-text-symbolic", tr("Lyrics"), "win.show-lyrics-panel"),
            ("rufin-waves-and-screen-symbolic", tr("Visualizer"), "win.show-visualizer-panel"),
            ("rufin-queue-symbolic", tr("Queue"), "win.toggle-queue"),
        ] {
            let button = header_button(gtk::Align::Center, icon);
            set_label(&button, &label);
            button.set_action_name(Some(action));
            right_rail.append(&button);
        }
        right_frame.append(&right_rail);
        right_split.set_end_child(Some(&right_frame));

        Self {
            left_header,
            right_header,
            left_tab,
            right_tab,
            right_frame,
            right_rail,
            right_rail_header,
            right_mode: Cell::new(RightSidebarMode::Visible),
        }
    }

    pub(super) fn right_mode(&self) -> RightSidebarMode {
        self.right_mode.get()
    }

    pub(super) fn right_header(&self) -> &gtk::Button {
        &self.right_header
    }

    pub(super) fn refresh_right_shortcut_tooltips(
        &self,
        input: &rufin_core::settings::shortcuts::InputSettings,
    ) {
        let tooltip = super::shortcuts::shortcut_tooltip(
            input, rufin_core::settings::shortcuts::ShortcutAction::ToggleRightSidebar,
        );
        self.right_header.set_tooltip_text(Some(&format!("{} · {}", tr("Collapse sidebar"), tooltip)));
        self.right_rail_header.set_tooltip_text(Some(&format!("{} · {}", tr("Expand sidebar"), tooltip)));
        self.right_tab.set_tooltip_text(Some(&tooltip));
    }

    /// Both sidebar shapes are already laid out during the morph. Reserve the
    /// same amount of space *inside* each existing surface and draw one shared
    /// control above them, rather than giving the header its own background.
    pub(super) fn attach_left(
        &self,
        sidebar: &gtk::Overlay,
        expanded: &gtk::Box,
        compact: &gtk::Box,
    ) {
        for shape in [expanded, compact] {
            let inset = gtk::Box::new(gtk::Orientation::Vertical, 0);
            inset.set_height_request(34);
            inset.set_can_target(false);
            inset.set_accessible_role(gtk::AccessibleRole::Presentation);
            shape.prepend(&inset);
        }
        sidebar.set_vexpand(true);
        sidebar.set_overflow(gtk::Overflow::Hidden);
        self.left_header.set_valign(gtk::Align::Start);
        self.left_header.set_margin_top(1);
        // Keep the button inside the surface, excluding the resize gutter.
        self.left_header.set_margin_end(super::layout::LEFT_PANE_SEPARATOR_WIDTH);
        sidebar.add_overlay(&self.left_header);
        sidebar.set_measure_overlay(&self.left_header, false);
        sidebar.set_clip_overlay(&self.left_header, true);
    }

    pub(super) fn bind(&self, shell: &Rc<Shell>) {
        for button in [&self.left_header, &self.left_tab] {
            let weak = Rc::downgrade(shell);
            button.connect_clicked(move |_| {
                let Some(shell) = weak.upgrade() else {
                    return;
                };
                let split = &shell.navigation_view.split_view;
                // If the saved visible shape cannot fit, retain the existing
                // temporary overlay escape hatch without changing its memory.
                if shell.left_sidebar_mode() == ResolvedLeftSidebarMode::Hidden {
                    if split.shows_sidebar() {
                        split.set_show_sidebar(false);
                        return;
                    }
                    if !left_sidebar_recovery_fits(
                        &shell.settings.current.borrow().layout,
                        shell.layout_width(),
                    ) {
                        split.set_show_sidebar(true);
                        return;
                    }
                }
                shell.toggle_active_left_sidebar_size();
            });
        }
        let weak = Rc::downgrade(shell);
        self.right_header.connect_clicked(move |_| {
            if let Some(shell) = weak.upgrade() {
                shell.set_right_sidebar_mode(RightSidebarMode::Compact);
            }
        });
        let weak = Rc::downgrade(shell);
        self.right_rail_header.connect_clicked(move |_| {
            if let Some(shell) = weak.upgrade() {
                show_right_sidebar(&shell);
            }
        });
        let weak = Rc::downgrade(shell);
        self.right_tab.connect_clicked(move |_| {
            let Some(shell) = weak.upgrade() else {
                return;
            };
            if shell.right_sidebar_visible() {
                return;
            }
            shell.restore_right_sidebar_mode();
        });
        // The same entry points work on both the header and its recovery tab.
        // No new panel state or side effects on the opposite sidebar.
        for (button, boundary) in [
            (&self.left_header, self.left_header.parent().unwrap_or_else(|| self.left_header.clone().upcast())),
            (&self.left_tab, self.left_tab.clone().upcast()),
        ] {
            let edge = boundary.downgrade();
            let weak = Rc::downgrade(shell);
            install_control_context_menu(button, Rc::new(move |target, _| {
                let Some(shell) = weak.upgrade() else { return };
                let current = shell.left_sidebar_mode();
                let menu = ContextMenuSurface::new(target, "left-sidebar-mode", None);
                if let Some(edge) = edge.upgrade() {
                    anchor_sidebar_menu(menu.popover(), target, &edge, gtk::PositionType::Right);
                }
                for (mode, resolved, label) in [
                    (LeftSidebarMode::Full, ResolvedLeftSidebarMode::Full, tr("Sidebar expanded")),
                    (LeftSidebarMode::Compact, ResolvedLeftSidebarMode::Compact, tr("Sidebar collapsed")),
                    (LeftSidebarMode::Hidden, ResolvedLeftSidebarMode::Hidden, tr("Sidebar hidden")),
                ] {
                    let weak = Rc::downgrade(&shell);
                    menu.append_fixed_choice(&label, current == resolved, move || {
                        if let Some(shell) = weak.upgrade() {
                            shell.set_active_left_sidebar_mode(mode);
                            if mode == LeftSidebarMode::Hidden {
                                shell.navigation_view.split_view.set_show_sidebar(false);
                            }
                        }
                    });
                }
                let weak = Rc::downgrade(&shell);
                menu.append_fixed_action(&tr("Restore default sidebar width"), "rufin-edit-undo-symbolic", move || {
                    if let Some(shell) = weak.upgrade() {
                        shell.restore_sidebar_width(true);
                    }
                });
                menu.popup();
            }));
        }
        for (button, boundary) in [
            (&self.right_header, self.right_frame.clone().upcast::<gtk::Widget>()),
            (&self.right_rail_header, self.right_frame.clone().upcast()),
            (&self.right_tab, self.right_tab.clone().upcast()),
        ] {
            let edge = boundary.downgrade();
            let weak = Rc::downgrade(shell);
            install_control_context_menu(button, Rc::new(move |target, _| {
                let Some(shell) = weak.upgrade() else { return };
                let current = shell.right_sidebar_mode();
                let menu = ContextMenuSurface::new(target, "right-sidebar-mode", None);
                if let Some(edge) = edge.upgrade() {
                    anchor_sidebar_menu(menu.popover(), target, &edge, gtk::PositionType::Left);
                }
                for (mode, label) in [
                    (RightSidebarMode::Visible, tr("Sidebar expanded")),
                    (RightSidebarMode::Compact, tr("Sidebar collapsed")),
                    (RightSidebarMode::Hidden, tr("Sidebar hidden")),
                ] {
                    let weak = Rc::downgrade(&shell);
                    menu.append_fixed_choice(&label, current == mode, move || {
                        if let Some(shell) = weak.upgrade() {
                            if mode == RightSidebarMode::Visible {
                                show_right_sidebar(&shell);
                            } else {
                                shell.set_right_sidebar_mode(mode);
                            }
                        }
                    });
                }
                let weak = Rc::downgrade(&shell);
                menu.append_fixed_action(&tr("Restore default sidebar width"), "rufin-edit-undo-symbolic", move || {
                    if let Some(shell) = weak.upgrade() {
                        shell.restore_sidebar_width(false);
                    }
                });
                menu.popup();
            }));
        }
        let weak = Rc::downgrade(shell);
        shell.navigation_view.split_view.connect_notify_local(
            Some("show-sidebar"),
            move |split, _| {
                if let Some(shell) = weak.upgrade() {
                    shell.chrome.panel_controls.sync_left(
                        shell.left_sidebar_mode(),
                        split.shows_sidebar(),
                    );
                }
            },
        );
    }

    pub(super) fn sync(
        &self,
        left_mode: ResolvedLeftSidebarMode,
        left_shown: bool,
        right_mode: RightSidebarMode,
    ) {
        self.sync_left(left_mode, left_shown);
        self.right_mode.set(right_mode);
        let right_shown = right_mode.is_visible();
        set_visible(&self.right_rail, right_mode == RightSidebarMode::Compact);
        set_visible(&self.right_frame, right_shown);
        set_visible(&self.right_tab, !right_shown);
    }

    fn sync_left(&self, mode: ResolvedLeftSidebarMode, shown: bool) {
        let (label, icon) = match mode {
            ResolvedLeftSidebarMode::Full => (tr("Collapse left sidebar"), "freequency-panel-collapse-left-symbolic"),
            ResolvedLeftSidebarMode::Compact => (tr("Expand sidebar"), "freequency-panel-expand-left-symbolic"),
            ResolvedLeftSidebarMode::Hidden => (tr("Hide left sidebar"), "freequency-panel-collapse-left-symbolic"),
        };
        set_label(&self.left_header, &label);
        if self.left_header.icon_name().as_deref() != Some(icon) {
            self.left_header.set_icon_name(icon);
        }
        let align = if mode == ResolvedLeftSidebarMode::Compact {
            gtk::Align::Center
        } else {
            gtk::Align::Start
        };
        if self.left_header.halign() != align {
            self.left_header.set_halign(align);
        }
        set_visible(&self.left_tab, !shown);
    }
}

/// The menu points to the *inner edge* of the real sidebar (or recovery tab),
/// even when the original header is inset from that edge. GTK retains its
/// native screen-edge fallback. Recompute only while this transient menu maps.
fn anchor_sidebar_menu(
    popover: &gtk::PopoverMenu,
    button: &gtk::Widget,
    boundary: &gtk::Widget,
    side: gtk::PositionType,
) {
    let weak_button = button.downgrade();
    let weak_boundary = boundary.downgrade();
    let previous = Cell::new(None);
    let update = Rc::new(move |popover: &gtk::PopoverMenu| {
        let (Some(button), Some(boundary)) = (weak_button.upgrade(), weak_boundary.upgrade()) else { return };
        let Some(root) = button.root() else { return };
        let Some(edge) = boundary.compute_bounds(&button) else { return };
        let Some(at) = button.compute_bounds(&root) else { return };
        let (x, y, gap) = sidebar_anchor_point(
            side == gtk::PositionType::Right,
            edge.x(),
            edge.width(),
            button.height(),
        );
        let width = popover.measure(gtk::Orientation::Horizontal, -1).1;
        let height = popover.measure(gtk::Orientation::Vertical, width).1;
        // Top-align with the button where possible, clamp to window vertically.
        let top = at.y().round() as i32;
        let offset_y = sidebar_menu_y_offset(top, y, height, root.height());
        let geometry = (x, y, gap, offset_y, root.width(), root.height());
        if previous.replace(Some(geometry)) != Some(geometry) {
            popover.set_position(side);
            popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x, y, 1, 1)));
            popover.set_offset(gap, offset_y);
        }
    });
    let shown = Rc::clone(&update);
    popover.connect_show(move |popover| shown(popover));
    let _ = popover.add_tick_callback(move |popover, _| {
        if !popover.is_visible() {
            return gtk::glib::ControlFlow::Break;
        }
        update(popover);
        gtk::glib::ControlFlow::Continue
    });
}

fn sidebar_anchor_point(on_right: bool, x: f32, width: f32, button_height: i32) -> (i32, i32, i32) {
    let edge = if on_right { x + width } else { x };
    (edge.round() as i32, button_height / 2, if on_right { 8 } else { -8 })
}

fn sidebar_menu_y_offset(top: i32, anchor_y: i32, height: i32, root_height: i32) -> i32 {
    top.clamp(0, (root_height - height).max(0)) - top - anchor_y + height / 2
}

fn show_right_sidebar(shell: &Rc<Shell>) {
    let fits = right_sidebar_fits_when_shown(
        &shell.settings.current.borrow().layout,
        shell.layout_width(),
    );
    shell.set_right_sidebar_visible(true);
    // Request persisted, but the resolver may still have to hide the panel.
    if !fits {
        shell.control_feedback.show_feedback_toast(tr(
            "Make the window wider to show the right sidebar",
        ));
    }
}

/// Check the saved recovery shape; the fit resolver operates on a clone
/// and must not overwrite either profile just because the window is narrow.
fn left_sidebar_recovery_fits(settings: &LayoutSettings, width: i32) -> bool {
    let mut requested = settings.clone();
    let profile = match resolve_layout(&requested, width).profile {
        ActiveLayoutProfile::Default => &mut requested.default_profile,
        ActiveLayoutProfile::Narrow => &mut requested.narrow_profile,
    };
    let mode = profile.left_recovery_mode();
    profile.set_left_sidebar_mode(mode);
    resolve_layout(&requested, width).left_sidebar != ResolvedLeftSidebarMode::Hidden
}

/// Check the requested presentation without changing either saved profile.
fn right_sidebar_fits_when_shown(settings: &LayoutSettings, width: i32) -> bool {
    let mut requested = settings.clone();
    match resolve_layout(&requested, width).profile {
        ActiveLayoutProfile::Default => {
            requested.default_profile.right_sidebar = RightSidebarMode::Visible;
        }
        ActiveLayoutProfile::Narrow => {
            requested.narrow_profile.right_sidebar = RightSidebarMode::Visible;
        }
    }
    resolve_layout(&requested, width).right_sidebar.is_visible()
}

fn header_button(align: gtk::Align, icon: &str) -> gtk::Button {
    gtk::Button::builder()
        .icon_name(icon)
        .halign(align)
        .valign(gtk::Align::Center)
        .width_request(32)
        .height_request(32)
        .css_classes(["freequency-panel-toggle"])
        .build()
}

fn edge_tab(align: gtk::Align, icon: &str) -> gtk::Button {
    let tab = gtk::Button::builder()
        .icon_name(icon)
        .halign(align)
        .valign(gtk::Align::Center)
        .width_request(32)
        .height_request(32)
        .visible(false)
        .css_classes(["freequency-panel-edge-tab"])
        .build();
    tab.add_css_class(if align == gtk::Align::Start {
        "freequency-panel-edge-left"
    } else {
        "freequency-panel-edge-right"
    });
    tab
}

fn set_visible(widget: &impl IsA<gtk::Widget>, visible: bool) {
    if widget.get_visible() != visible {
        widget.set_visible(visible);
    }
}

fn set_label(button: &gtk::Button, label: &str) {
    if button.tooltip_text().as_deref() != Some(label) {
        button.set_tooltip_text(Some(label));
        button.update_property(&[gtk::accessible::Property::Label(label)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_panel_edge_menu_anchors_follow_inward_edges() {
        // Full and compact, with the header inset at different positions.
        assert_eq!(sidebar_anchor_point(true, -8.0, 230.0, 32), (222, 16, 8));
        assert_eq!(sidebar_anchor_point(true, -20.0, 72.0, 32), (52, 16, 8));
        assert_eq!(sidebar_anchor_point(false, -260.0, 300.0, 32), (-260, 16, -8));
        assert_eq!(sidebar_anchor_point(false, -20.0, 72.0, 32), (-20, 16, -8));
        assert_eq!(sidebar_anchor_point(true, 0.0, 32.0, 32), (32, 16, 8));
        assert_eq!(sidebar_anchor_point(false, 0.0, 32.0, 32), (0, 16, -8));
        assert_eq!(sidebar_menu_y_offset(50, 16, 100, 900), 34);
        assert_eq!(sidebar_menu_y_offset(850, 16, 100, 900), -16);
    }

    #[test]
    fn freequency_panel_edge_recovery_fit_preserves_hidden_preferences() {
        let mut settings = LayoutSettings::default();
        settings.default_profile.set_left_sidebar_mode(LeftSidebarMode::Hidden);
        settings.narrow_profile.set_left_sidebar_mode(LeftSidebarMode::Hidden);
        let before = settings.clone();
        assert!(left_sidebar_recovery_fits(&settings, 1920));
        assert!(!left_sidebar_recovery_fits(&settings, 450));
        assert_eq!(settings, before);
    }

    #[test]
    fn freequency_panel_edge_reopen_fits_without_changing_profiles() {
        let mut settings = LayoutSettings::default();
        settings.default_profile.right_sidebar = RightSidebarMode::Hidden;
        settings.narrow_profile.right_sidebar = RightSidebarMode::Hidden;
        assert!(right_sidebar_fits_when_shown(&settings, 1920));
        assert!(!right_sidebar_fits_when_shown(&settings, 450));
        assert_eq!(
            settings.default_profile.right_sidebar,
            RightSidebarMode::Hidden
        );
        assert_eq!(
            settings.narrow_profile.right_sidebar,
            RightSidebarMode::Hidden
        );
    }
}
