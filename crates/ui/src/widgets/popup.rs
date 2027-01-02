use adw::prelude::*;

const LIGHT_DISMISS_CLASS: &str = "light-dismiss-dialog";

pub fn present_light_dismiss_dialog<D>(dialog: &D, parent: &impl IsA<gtk::Widget>)
where
    D: IsA<adw::Dialog> + Clone + 'static,
{
    install_light_dismiss(dialog);
    hide_popover_while_open(dialog, parent);
    dialog.present(Some(parent));
}

/// Full editors/settings use a separate native window on Windows. Keep their
/// modal lifetime (including close-attempt and selected-source cleanup) but let
/// the OS move and resize the editor without moving the player. Lightweight
/// popovers and confirmations still use the embedded dialog path.
pub fn present_independent_dialog<D>(dialog: &D, parent: &impl IsA<gtk::Widget>)
where
    D: IsA<adw::Dialog> + Clone + 'static,
{
    if !cfg!(target_os = "windows") {
        present_light_dismiss_dialog(dialog, parent);
        return;
    }
    let Some(owner) = parent.root().and_downcast::<gtk::Window>() else {
        present_light_dismiss_dialog(dialog, parent);
        return;
    };
    // Reopening an active settings window must not replace its draft or attach
    // another popover-restoration handler.
    if let Some(window) = dialog.root().and_downcast::<gtk::Window>() {
        window.present();
        return;
    }
    hide_popover_while_open(dialog, parent);
    // AdwDialog supports presenting without an embedding parent.
    dialog.present(None::<&gtk::Widget>);
    if let Some(window) = dialog.root().and_downcast::<gtk::Window>() {
        window.set_transient_for(Some(&owner));
        window.set_destroy_with_parent(true);
        window.set_modal(true);
        window.set_resizable(true);
        // Source selectors and shortcuts still resolve the original window's
        // actions, rather than silently losing them in the separate root.
        if let Some(application_window) = owner.downcast_ref::<gtk::ApplicationWindow>() {
            window.insert_action_group("win", Some(application_window));
            if let Some(application) = application_window.application() {
                window.insert_action_group("app", Some(&application));
            }
        }
    }
}

/// Dialogs draw inside the window, under any open popover: the popover holding `parent` hides
/// while `dialog` is open and comes back when it closes.
pub fn hide_popover_while_open(dialog: &impl IsA<adw::Dialog>, parent: &impl IsA<gtk::Widget>) {
    let Some(popover) = parent
        .ancestor(gtk::Popover::static_type())
        .and_downcast::<gtk::Popover>()
        .filter(|popover| popover.is_visible())
    else {
        return;
    };
    // A floating dock editor is borrowed from its compact slot. Hiding
    // it for a confirmation dialog is not a request to return to compact.
    let dock_instrument = popover.has_css_class("freequency-dock-instrument-popover")
        || popover.has_css_class("freequency-queue-popover");
    if dock_instrument {
        popover.add_css_class("freequency-dock-dialog-suspended");
    }
    popover.popdown();
    let popover = popover.downgrade();
    dialog.connect_closed(move |_| {
        if let Some(popover) = popover.upgrade() {
            if dock_instrument {
                popover.remove_css_class("freequency-dock-dialog-suspended");
            }
            if popover.parent().is_some() {
                popover.popup();
            }
        }
    });
}

/// Presents a dialog at the large popup width and as tall as its content, up to the large popup
/// height: a page's Customize display, a plugin's page.
pub fn present_settings_dialog<D>(dialog: &D, window: &impl IsA<gtk::Widget>)
where
    D: IsA<adw::Dialog> + Clone + 'static,
{
    let width = crate::widgets::layout::large_popup_content_width(560);
    let natural_height = dialog
        .child()
        .expect("Preferences dialog content")
        .measure(gtk::Orientation::Vertical, width)
        .1;
    let max_height = crate::widgets::layout::large_popup_content_height(window.height(), 640);
    dialog.set_content_width(width);
    dialog.set_content_height(natural_height.min(max_height));
    present_independent_dialog(dialog, window);
}

pub fn install_light_dismiss<D>(dialog: &D)
where
    D: IsA<adw::Dialog> + Clone + 'static,
{
    let dialog = dialog.clone().upcast::<adw::Dialog>();
    if dialog.has_css_class(LIGHT_DISMISS_CLASS) {
        return;
    }
    dialog.add_css_class(LIGHT_DISMISS_CLASS);

    let click = gtk::GestureClick::new();
    click.set_button(0);
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    let dialog_weak = dialog.downgrade();
    click.connect_pressed(move |gesture, _, x, y| {
        let Some(dialog) = dialog_weak.upgrade() else {
            return;
        };
        if dialog_child_contains(&dialog, x, y) {
            return;
        }
        gesture.set_state(gtk::EventSequenceState::Claimed);
        dialog.close();
    });
    dialog.add_controller(click);
}

fn dialog_child_contains(dialog: &adw::Dialog, x: f64, y: f64) -> bool {
    let Some(child) = dialog.child().or_else(|| dialog.first_child()) else {
        return true;
    };
    child
        .compute_bounds(dialog)
        .is_none_or(|bounds| bounds.contains_point(&gtk::graphene::Point::new(x as f32, y as f32)))
}

use std::cell::RefCell;
#[derive(Default)]
pub struct SelectedDialogState {
    dialogs: RefCell<Vec<gtk::glib::WeakRef<adw::Dialog>>>,
}

impl SelectedDialogState {
    pub fn register(&self, dialog: &adw::Dialog) {
        let mut dialogs = self.dialogs.borrow_mut();
        dialogs.retain(|current| current.upgrade().is_some());
        if !dialogs
            .iter()
            .filter_map(gtk::glib::WeakRef::upgrade)
            .any(|current| current == *dialog)
        {
            dialogs.push(dialog.downgrade());
        }
    }
}

impl Drop for SelectedDialogState {
    fn drop(&mut self) {
        for dialog in self.dialogs.get_mut().drain(..) {
            if let Some(dialog) = dialog.upgrade() {
                dialog.force_close();
            }
        }
    }
}
