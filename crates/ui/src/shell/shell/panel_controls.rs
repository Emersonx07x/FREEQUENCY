//! Sidebar-owned controls in library mode. The edge tabs are overlays, not layout columns:
//! hiding a sidebar makes all of its width available to the page.
use std::rc::Rc;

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
        set_label(&right_header, &tr("Hide right sidebar"));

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
        right_split.set_end_child(Some(&right_frame));

        Self {
            left_header,
            right_header,
            left_tab,
            right_tab,
            right_frame,
        }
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
        self.right_header.set_tooltip_text(Some(&tooltip));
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
                // Preserve the old responsive overlay reveal, including its close operation.
                if shell.left_sidebar_mode() == ResolvedLeftSidebarMode::Hidden
                    && (split.shows_sidebar() || shell.layout_width() < 900)
                {
                    split.set_show_sidebar(!split.shows_sidebar());
                } else {
                    shell.toggle_active_left_sidebar_size();
                }
            });
        }
        let weak = Rc::downgrade(shell);
        self.right_header.connect_clicked(move |_| {
            if let Some(shell) = weak.upgrade() {
                shell.set_right_sidebar_visible(false);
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
            show_right_sidebar(&shell);
        });
        // The same entry points work on both the header and its recovery tab.
        // No new panel state or side effects on the opposite sidebar.
        for button in [&self.left_header, &self.left_tab] {
            let weak = Rc::downgrade(shell);
            install_control_context_menu(button, Rc::new(move |target, _| {
                let Some(shell) = weak.upgrade() else { return };
                let current = shell.left_sidebar_mode();
                let menu = ContextMenuSurface::new(target, "left-sidebar-mode", None);
                for (mode, resolved, label) in [
                    (LeftSidebarMode::Full, ResolvedLeftSidebarMode::Full, tr("Expanded")),
                    (LeftSidebarMode::Compact, ResolvedLeftSidebarMode::Compact, tr("Compact")),
                    (LeftSidebarMode::Hidden, ResolvedLeftSidebarMode::Hidden, tr("Hidden")),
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
                menu.popup();
            }));
        }
        // The current right sidebar has two presentations; don't expose a
        // fictitious compact mode before a real compact surface exists.
        for button in [&self.right_header, &self.right_tab] {
            let weak = Rc::downgrade(shell);
            install_control_context_menu(button, Rc::new(move |target, _| {
                let Some(shell) = weak.upgrade() else { return };
                let current = shell.right_sidebar_visible();
                let menu = ContextMenuSurface::new(target, "right-sidebar-mode", None);
                for (visible, label) in [(true, tr("Expanded")), (false, tr("Hidden"))] {
                    let weak = Rc::downgrade(&shell);
                    menu.append_fixed_choice(&label, current == visible, move || {
                        if let Some(shell) = weak.upgrade() {
                            if visible {
                                show_right_sidebar(&shell);
                            } else {
                                shell.set_right_sidebar_visible(false);
                            }
                        }
                    });
                }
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
        right_shown: bool,
    ) {
        self.sync_left(left_mode, left_shown);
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
