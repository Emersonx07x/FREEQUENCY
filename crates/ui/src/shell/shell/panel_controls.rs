//! Sidebar-owned controls in library mode. The click strips reuse the reserved
//! pane separators and outer shell gutters; they never cover the page.
use std::{cell::{Cell, RefCell}, rc::Rc, time::Duration};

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
    right_mode: Cell<RightSidebarMode>,
    right_media_opacity: Cell<Option<u8>>,
    right_material: gtk::CssProvider,
    right_resize: gtk::Box,
    right_shortcut: RefCell<Option<String>>,
    // Own the popup widgets; detach them before dropping their anchors.
    edge_tooltips: [EdgeTooltip; 4],
}

impl PanelControls {
    pub(super) fn new(
        shell_edge_host: &gtk::Overlay,
        right_overlay: &gtk::Overlay,
        right_split: &gtk::Paned,
        right_slot: &gtk::ScrolledWindow,
        right_resize: &gtk::Box,
    ) -> Self {
        let left_header = edge_strip(gtk::Align::End, "freequency-panel-collapse-left-symbolic");
        let right_header = edge_strip(gtk::Align::Start, "freequency-panel-collapse-right-symbolic");
        left_header.add_css_class("freequency-strip-left");
        right_header.add_css_class("freequency-strip-right");
        let right_material = gtk::CssProvider::new();
        right_resize.add_css_class("freequency-resize-right");
        #[allow(deprecated)]
        {
            right_header.style_context().add_provider(&right_material, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
            right_resize.style_context().add_provider(&right_material, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }
        right_overlay.add_overlay(&right_header);
        right_overlay.set_measure_overlay(&right_header, false);
        right_overlay.set_clip_overlay(&right_header, true);
        right_header.set_margin_start(right_split.position().max(0));
        let edge = right_header.downgrade();
        right_split.connect_position_notify(move |split| {
            if let Some(edge) = edge.upgrade() {
                edge.set_margin_start(split.position().max(0));
            }
        });
        set_label(&left_header, &tr("Collapse left sidebar"));
        set_label(&right_header, &tr("Collapse sidebar"));

        let left_tab = edge_tab(gtk::Align::Start, "freequency-panel-expand-left-symbolic");
        let right_tab = edge_tab(gtk::Align::End, "freequency-panel-expand-right-symbolic");
        set_label(&left_tab, &tr("Show left sidebar"));
        set_label(&right_tab, &tr("Show right sidebar"));
        for tab in [&left_tab, &right_tab] {
            shell_edge_host.add_overlay(tab);
            shell_edge_host.set_measure_overlay(tab, false);
            shell_edge_host.set_clip_overlay(tab, true);
        }

        // Keep resize in the adjacent inner margin, not on the click strip.
        right_slot.set_margin_start(super::layout::SIDEBAR_RESIZE_WIDTH);
        right_split.set_end_child(None::<&gtk::Widget>);
        let right_frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
        right_frame.set_overflow(gtk::Overflow::Hidden);
        right_frame.append(right_slot);
        // Compact is a real, width-reserving rail, not the hidden recovery tab.
        // Its controls invoke existing actions; it owns no media, queue or DSP state.
        let right_rail = gtk::Box::new(gtk::Orientation::Vertical, 0);
        right_rail.set_size_request(super::layout::COMPACT_RAIL_WIDTH, -1);
        right_rail.set_vexpand(true);
        right_rail.set_visible(false);
        right_rail.add_css_class("freequency-right-rail");
        for (icon, label, action) in [
            ("rufin-rich-text-symbolic", "Lyrics", "win.show-lyrics-panel"),
            ("rufin-waves-and-screen-symbolic", "Visualizer", "win.show-visualizer-panel"),
            ("rufin-queue-symbolic", "Queue", "win.toggle-queue"),
        ] {
            let button = super::navigation::rail_item_button(label, icon);
            button.add_css_class("freequency-panel-toggle");
            set_label(&button, &tr(label));
            button.set_action_name(Some(action));
            right_rail.append(&button);
        }
        right_frame.append(&right_rail);
        right_split.set_end_child(Some(&right_frame));

        let edge_tooltips = [
            EdgeTooltip::new(&left_header, gtk::PositionType::Right),
            EdgeTooltip::new(&left_tab, gtk::PositionType::Right),
            EdgeTooltip::new(&right_header, gtk::PositionType::Left),
            EdgeTooltip::new(&right_tab, gtk::PositionType::Left),
        ];
        Self {
            left_header,
            right_header,
            left_tab,
            right_tab,
            right_frame,
            right_rail,
            right_mode: Cell::new(RightSidebarMode::Visible),
            right_media_opacity: Cell::new(None),
            right_material,
            right_resize: right_resize.clone(),
            right_shortcut: RefCell::new(None),
            edge_tooltips,
        }
    }

    pub(super) fn right_mode(&self) -> RightSidebarMode {
        self.right_mode.get()
    }

    pub(super) fn refresh_right_shortcut_tooltips(
        &self,
        input: &rufin_core::settings::shortcuts::InputSettings,
    ) {
        let tooltip = super::shortcuts::shortcut_tooltip(
            input, rufin_core::settings::shortcuts::ShortcutAction::ToggleRightSidebar,
        );
        self.right_shortcut.replace(Some(tooltip.clone()));
        self.sync_right_label();
        set_strip_tooltip(&self.right_tab, &format!("{} · {tooltip}", tr("Show right sidebar")));
    }

    fn sync_right_label(&self) {
        let label = if self.right_mode.get() == RightSidebarMode::Compact {
            tr("Expand sidebar")
        } else {
            tr("Collapse sidebar")
        };
        let tooltip = self.right_shortcut.borrow().as_ref()
            .map(|shortcut| format!("{label} · {shortcut}")).unwrap_or_else(|| label.clone());
        if self.right_header.tooltip_text().as_deref() != Some(tooltip.as_str()) {
            set_strip_tooltip(&self.right_header, &tooltip);
            self.right_header.update_property(&[gtk::accessible::Property::Label(&label)]);
        }
    }

    /// Match the existing Artist Motion background's alpha, not its pixels.
    /// The material is applied only to the strip background; the icon stays opaque.
    fn set_right_media_opacity(&self, opacity: Option<u8>) {
        if self.right_media_opacity.replace(opacity) != opacity {
            self.sync_right_material();
        }
    }

    fn sync_right_material(&self) {
        if let Some(theme_percent) = right_media_theme_percent(self.right_mode.get(), self.right_media_opacity.get()) {
            self.right_material.load_from_string(&format!(
                "button.freequency-strip-right.artist-motion-edge:not(:hover):not(:active), button.freequency-strip-right.artist-motion-edge.edge-hover-disabled:not(:active), .freequency-resize-right.artist-motion-edge {{ background: color-mix(in srgb, var(--shell-right-sidebar-bg-color) {theme_percent}%, transparent); }}"
            ));
            self.right_header.add_css_class("artist-motion-edge");
            self.right_resize.add_css_class("artist-motion-edge");
        } else {
            self.right_header.remove_css_class("artist-motion-edge");
            self.right_resize.remove_css_class("artist-motion-edge");
            self.right_material.load_from_string("");
        }
    }

    /// Reserve the resize lane only in the expanded shape; compact keeps
    /// its full icon and label width. Both share the existing click gutter.
    pub(super) fn attach_left(
        &self,
        sidebar: &gtk::Overlay,
        expanded: &gtk::Box,
        compact: &gtk::Box,
    ) {
        expanded.set_margin_end(super::layout::LEFT_PANE_SEPARATOR_WIDTH + super::layout::SIDEBAR_RESIZE_WIDTH);
        compact.set_margin_end(super::layout::LEFT_PANE_SEPARATOR_WIDTH);
        sidebar.set_vexpand(true);
        sidebar.set_overflow(gtk::Overflow::Hidden);
        sidebar.add_overlay(&self.left_header);
        sidebar.set_measure_overlay(&self.left_header, false);
        sidebar.set_clip_overlay(&self.left_header, true);
    }

    pub(super) fn sync_edge_preferences(&self, layout: &LayoutSettings) {
        for (button, tooltip) in [&self.left_header, &self.left_tab, &self.right_header, &self.right_tab]
            .into_iter().zip(&self.edge_tooltips)
        {
            if layout.sidebar_edge_hover {
                button.remove_css_class("edge-hover-disabled");
            } else {
                button.add_css_class("edge-hover-disabled");
            }
            tooltip.set_enabled(layout.sidebar_edge_tooltips);
        }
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
                if shell.right_sidebar_mode() == RightSidebarMode::Compact {
                    show_right_sidebar(&shell);
                } else {
                    shell.set_right_sidebar_mode(RightSidebarMode::Compact);
                }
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
            (&self.left_header, self.left_header.clone().upcast::<gtk::Widget>()),
            (&self.left_tab, self.left_tab.clone().upcast()),
        ] {
            let edge = boundary.downgrade();
            let weak = Rc::downgrade(shell);
            let open: crate::widgets::interactions::ContextMenuOpen = Rc::new(move |target, _| {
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
                append_resize_lock(&menu, &shell, true);
                menu.popup();
            });
            install_control_context_menu(button, Rc::clone(&open));
            if button == &self.left_header {
                if let Some(background) = button.parent() {
                    install_sidebar_background_menu(&background, button, open);
                }
            }
        }
        for (button, boundary) in [
            (&self.right_header, self.right_header.clone().upcast::<gtk::Widget>()),
            (&self.right_tab, self.right_tab.clone().upcast()),
        ] {
            let edge = boundary.downgrade();
            let weak = Rc::downgrade(shell);
            let open: crate::widgets::interactions::ContextMenuOpen = Rc::new(move |target, _| {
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
                append_resize_lock(&menu, &shell, false);
                menu.popup();
            });
            install_control_context_menu(button, Rc::clone(&open));
            if button == &self.right_header {
                install_sidebar_background_menu(&self.right_frame, button, open);
            }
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
        if self.right_mode.replace(right_mode) != right_mode {
            self.sync_right_material();
        }
        let right_shown = right_mode.is_visible();
        set_visible(&self.right_rail, right_mode == RightSidebarMode::Compact);
        set_visible(&self.right_frame, right_shown);
        set_visible(&self.right_header, right_shown);
        let icon = if right_mode == RightSidebarMode::Compact {
            "freequency-panel-expand-right-symbolic"
        } else {
            "freequency-panel-collapse-right-symbolic"
        };
        self.sync_right_label();
        set_edge_icon(&self.right_header, icon);
        set_visible(&self.right_tab, !right_shown);
    }

    fn sync_left(&self, mode: ResolvedLeftSidebarMode, shown: bool) {
        let (label, icon) = match mode {
            ResolvedLeftSidebarMode::Full => (tr("Collapse left sidebar"), "freequency-panel-collapse-left-symbolic"),
            ResolvedLeftSidebarMode::Compact => (tr("Expand sidebar"), "freequency-panel-expand-left-symbolic"),
            ResolvedLeftSidebarMode::Hidden => (tr("Hide left sidebar"), "freequency-panel-collapse-left-symbolic"),
        };
        set_label(&self.left_header, &label);
        set_edge_icon(&self.left_header, icon);
        set_visible(&self.left_tab, !shown);
    }
}

/// One delayed, non-interactive tooltip for each strip. The anchor is the
/// arrow's center, not the pointer. Cancel on leave, press, unmap or mode change.
struct EdgeTooltip {
    popup: gtk::Popover,
    pending: Rc<RefCell<Option<gtk::glib::SourceId>>>,
    enabled: Rc<Cell<bool>>,
}

fn dismiss_edge_tooltip(pending: &RefCell<Option<gtk::glib::SourceId>>, popup: &gtk::Popover) {
    if let Some(source) = pending.borrow_mut().take() {
        source.remove();
    }
    popup.popdown();
}

impl EdgeTooltip {
    fn new(button: &gtk::Button, side: gtk::PositionType) -> Self {
        let label = gtk::Label::new(None);
        label.set_wrap(true);
        label.set_max_width_chars(28);
        let popup = gtk::Popover::builder()
            .child(&label)
            .position(side)
            .has_arrow(false)
            .autohide(false)
            .can_target(false)
            .focusable(false)
            .css_classes(["freequency-edge-tooltip"])
            .build();
        popup.set_parent(button);
        let pending = Rc::new(RefCell::new(None));
        let enabled = Rc::new(Cell::new(true));
        let motion = gtk::EventControllerMotion::new();
        let weak_button = button.downgrade();
        let weak_popup = popup.downgrade();
        let due = Rc::clone(&pending);
        let active = Rc::clone(&enabled);
        motion.connect_enter(move |_, _, _| {
            let Some(popup) = weak_popup.upgrade() else { return };
            dismiss_edge_tooltip(&due, &popup);
            if !active.get() { return; }
            let timer = Rc::clone(&due);
            let allow = Rc::clone(&active);
            let button = weak_button.clone();
            let popup = weak_popup.clone();
            let source = gtk::glib::timeout_add_local_once(Duration::from_millis(450), move || {
                timer.borrow_mut().take();
                let (Some(button), Some(popup)) = (button.upgrade(), popup.upgrade()) else { return };
                if !allow.get() || !button.is_mapped() || !button.is_sensitive() { return; }
                let Some(text) = button.tooltip_text() else { return };
                if let Some(label) = popup.child().and_downcast::<gtk::Label>() {
                    label.set_label(&text);
                }
                point_edge_tooltip(&popup, &button, side);
                popup.popup();
            });
            due.replace(Some(source));
        });
        let weak = popup.downgrade();
        let due = Rc::clone(&pending);
        motion.connect_leave(move |_| {
            if let Some(popup) = weak.upgrade() { dismiss_edge_tooltip(&due, &popup); }
        });
        button.add_controller(motion);
        let press = gtk::GestureClick::new();
        press.set_button(0);
        press.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = popup.downgrade();
        let due = Rc::clone(&pending);
        press.connect_pressed(move |_, _, _, _| {
            if let Some(popup) = weak.upgrade() { dismiss_edge_tooltip(&due, &popup); }
        });
        button.add_controller(press);
        let weak = popup.downgrade();
        let due = Rc::clone(&pending);
        button.connect_unmap(move |_| {
            if let Some(popup) = weak.upgrade() { dismiss_edge_tooltip(&due, &popup); }
        });
        let weak = popup.downgrade();
        let due = Rc::clone(&pending);
        button.connect_notify_local(Some("tooltip-text"), move |_, _| {
            if let Some(popup) = weak.upgrade() { dismiss_edge_tooltip(&due, &popup); }
        });
        // Follow a resize while mapped, without keeping an idle frame callback.
        let weak_button = button.downgrade();
        let tick = Rc::new(RefCell::new(None::<gtk::TickCallbackId>));
        let mapped_tick = Rc::clone(&tick);
        popup.connect_map(move |popup| {
            if let Some(previous) = mapped_tick.borrow_mut().take() { previous.remove(); }
            let button = weak_button.clone();
            let previous = Cell::new(None);
            let id = popup.add_tick_callback(move |popup, _| {
                let Some(button) = button.upgrade() else { return gtk::glib::ControlFlow::Break };
                let size = (button.width(), button.height());
                if previous.replace(Some(size)) != Some(size) {
                    point_edge_tooltip(popup, &button, side);
                }
                gtk::glib::ControlFlow::Continue
            });
            mapped_tick.replace(Some(id));
        });
        popup.connect_unmap(move |_| {
            if let Some(id) = tick.borrow_mut().take() { id.remove(); }
        });
        Self { popup, pending, enabled }
    }

    fn set_enabled(&self, enabled: bool) {
        if self.enabled.replace(enabled) != enabled && !enabled {
            dismiss_edge_tooltip(&self.pending, &self.popup);
        }
    }
}

impl Drop for EdgeTooltip {
    fn drop(&mut self) {
        dismiss_edge_tooltip(&self.pending, &self.popup);
        if self.popup.parent().is_some() {
            self.popup.unparent();
        }
    }
}

fn point_edge_tooltip(popup: &gtk::Popover, button: &gtk::Button, side: gtk::PositionType) {
    let (x, y, gap) = sidebar_anchor_point(
        side == gtk::PositionType::Right, 0.0, button.width() as f32, button.height());
    popup.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x, y, 1, 1)));
    popup.set_offset(gap, 0);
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
        // Center on the entire strip, regardless of the pointer position.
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
    let center = top + anchor_y;
    (center - height / 2).clamp(0, (root_height - height).max(0)) + height / 2 - center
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

fn append_resize_lock(menu: &ContextMenuSurface, shell: &Rc<Shell>, left: bool) {
    let locked = shell.settings.current.borrow().layout.sidebar_resize_locked(left);
    let label = if locked { tr("Unlock sidebar resizing") } else { tr("Lock sidebar resizing") };
    let weak = Rc::downgrade(shell);
    menu.append_fixed_action(&label, "rufin-system-lock-screen-symbolic", move || {
        if let Some(shell) = weak.upgrade() { shell.toggle_sidebar_resize_lock(left); }
    });
}

fn install_sidebar_background_menu(
    background: &impl IsA<gtk::Widget>,
    edge: &gtk::Button,
    open: crate::widgets::interactions::ContextMenuOpen,
) {
    let background = background.as_ref();
    let weak_background = background.downgrade();
    let weak_edge = edge.downgrade();
    let click = gtk::GestureClick::new();
    click.set_button(3);
    click.set_propagation_phase(gtk::PropagationPhase::Bubble);
    click.connect_pressed(move |gesture, _, x, y| {
        let (Some(background), Some(edge)) = (weak_background.upgrade(), weak_edge.upgrade()) else { return };
        let Some(mut picked) = background.pick(x, y, gtk::PickFlags::DEFAULT) else { return };
        while picked != background {
            // Only blank layout surfaces qualify: never intercept a button, row,
            // text, slider, image, playlist or other contextual item.
            if !(picked.is::<gtk::Box>() || picked.is::<gtk::Overlay>()
                || picked.is::<gtk::ScrolledWindow>() || picked.is::<gtk::Viewport>())
            { return; }
            let Some(parent) = picked.parent() else { return };
            picked = parent;
        }
        gesture.set_state(gtk::EventSequenceState::Claimed);
        open(edge.upcast_ref(), None);
    });
    background.add_controller(click);
}

fn edge_strip(align: gtk::Align, icon: &str) -> gtk::Button {
    let image = gtk::Image::builder().icon_name(icon).pixel_size(14).build();
    gtk::Button::builder()
        .child(&image)
        .halign(align)
        .valign(gtk::Align::Fill)
        .vexpand(true)
        .width_request(super::layout::SHELL_GUTTER_WIDTH)
        .css_classes(["freequency-panel-edge-strip"])
        .build()
}

fn set_edge_icon(button: &gtk::Button, icon: &str) {
    if let Some(image) = button.child().and_downcast::<gtk::Image>() {
        if image.icon_name().as_deref() != Some(icon) {
            image.set_icon_name(Some(icon));
        }
    }
}

fn right_media_theme_percent(mode: RightSidebarMode, opacity: Option<u8>) -> Option<u8> {
    if mode == RightSidebarMode::Visible {
        opacity.map(|alpha| 100 - alpha.min(100))
    } else {
        None
    }
}

fn edge_tab(align: gtk::Align, icon: &str) -> gtk::Button {
    let tab = edge_strip(align, icon);
    tab.set_visible(false);
    tab.add_css_class(if align == gtk::Align::Start {
        "freequency-strip-left"
    } else {
        "freequency-strip-right"
    });
    tab
}

impl Shell {
    pub(crate) fn set_right_sidebar_artist_material(&self, opacity: Option<u8>) {
        self.chrome.panel_controls.set_right_media_opacity(opacity);
    }
}

fn set_visible(widget: &impl IsA<gtk::Widget>, visible: bool) {
    if widget.get_visible() != visible {
        widget.set_visible(visible);
    }
}

fn set_strip_tooltip(button: &gtk::Button, text: &str) {
    // Retain the text as widget state, but suppress the native pointer-following tooltip.
    button.set_tooltip_text(Some(text));
    if button.has_css_class("freequency-panel-edge-strip") {
        button.set_has_tooltip(false);
    }
}

fn set_label(button: &gtk::Button, label: &str) {
    if button.tooltip_text().as_deref() != Some(label) {
        set_strip_tooltip(button, label);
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
        assert_eq!(sidebar_menu_y_offset(50, 16, 100, 900), 0);
        assert_eq!(sidebar_menu_y_offset(850, 16, 100, 900), -16);
        assert_eq!(sidebar_menu_y_offset(40, 400, 180, 900), 0);
        assert_eq!(sidebar_menu_y_offset(0, 8, 100, 900), 42);
    }

    #[test]
    fn freequency_panel_edge_artist_material_only_follows_expanded_motion() {
        assert_eq!(right_media_theme_percent(RightSidebarMode::Visible, Some(38)), Some(62));
        assert_eq!(right_media_theme_percent(RightSidebarMode::Visible, Some(19)), Some(81));
        assert_eq!(right_media_theme_percent(RightSidebarMode::Visible, None), None);
        assert_eq!(right_media_theme_percent(RightSidebarMode::Compact, Some(38)), None);
        assert_eq!(right_media_theme_percent(RightSidebarMode::Hidden, Some(38)), None);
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
