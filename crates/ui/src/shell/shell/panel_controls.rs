//! Sidebar-owned controls in library mode. The edge tabs are overlays, not layout columns:
//! hiding a sidebar makes all of its width available to the page.
use std::rc::Rc;

use adw::prelude::*;
use localization::tr;
use rufin_core::settings::{LayoutSettings, RightSidebarMode};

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
        let left_header = header_button(gtk::Align::Start, "rufin-sidebar-collapse-left-symbolic");
        let right_header = header_button(gtk::Align::End, "rufin-sidebar-collapse-right-symbolic");
        set_label(&left_header, &tr("Collapse left sidebar"));
        set_label(&right_header, &tr("Hide right sidebar"));

        let left_tab = edge_tab(gtk::Align::Start, "rufin-go-next-symbolic");
        let right_tab = edge_tab(gtk::Align::End, "rufin-go-previous-symbolic");
        set_label(&left_tab, &tr("Show left sidebar"));
        set_label(&right_tab, &tr("Show right sidebar"));
        for tab in [&left_tab, &right_tab] {
            shell_layout.add_overlay(tab);
            shell_layout.set_measure_overlay(tab, false);
            shell_layout.set_clip_overlay(tab, true);
        }

        // The header is outside the scroller so it never disappears on scroll or when
        // the right panel's lyrics, queue and visualizer modules are rearranged.
        right_split.set_end_child(None::<&gtk::Widget>);
        let right_frame = gtk::Box::new(gtk::Orientation::Vertical, 4);
        right_frame.set_overflow(gtk::Overflow::Hidden);
        right_frame.append(&header(&right_header, "freequency-right-panel-header"));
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

    pub(super) fn left_frame(&self, sidebar: &gtk::Overlay) -> gtk::Box {
        let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
        frame.set_overflow(gtk::Overflow::Hidden);
        let header = header(&self.left_header, "freequency-left-panel-header");
        // Same trailing gutter as the navigation's full and compact surfaces.
        header.set_margin_end(super::layout::LEFT_PANE_SEPARATOR_WIDTH);
        frame.append(&header);
        sidebar.set_vexpand(true);
        frame.append(sidebar);
        frame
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
        });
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
        let label = match mode {
            ResolvedLeftSidebarMode::Full => tr("Collapse left sidebar"),
            ResolvedLeftSidebarMode::Compact | ResolvedLeftSidebarMode::Hidden => {
                tr("Hide left sidebar")
            }
        };
        set_label(&self.left_header, &label);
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
        .width_request(30)
        .height_request(30)
        .css_classes(["flat", "freequency-panel-toggle"])
        .build()
}

fn header(button: &gtk::Button, class: &str) -> gtk::Overlay {
    let row = gtk::Overlay::new();
    row.add_css_class(class);
    row.add_css_class("freequency-panel-header");
    // Do not increase the sidebar's minimum horizontal size during a width animation.
    let base = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    base.set_height_request(32);
    row.set_child(Some(&base));
    row.add_overlay(button);
    row.set_measure_overlay(button, false);
    row.set_clip_overlay(button, true);
    row
}

fn edge_tab(align: gtk::Align, icon: &str) -> gtk::Button {
    let tab = gtk::Button::builder()
        .icon_name(icon)
        .halign(align)
        .valign(gtk::Align::Center)
        .width_request(30)
        .height_request(36)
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
