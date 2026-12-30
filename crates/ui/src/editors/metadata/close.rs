//! One close policy for the individual editor and the entire batch.
use adw::prelude::*;
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Decision {
    Close,
    Confirm,
    Wait,
}

pub(super) fn decision(busy: bool, dirty: bool) -> Decision {
    if busy {
        Decision::Wait
    } else if dirty {
        Decision::Confirm
    } else {
        Decision::Close
    }
}

/// Close attempts (including Cancel, Esc, window controls and light dismissal)
/// go through one policy. Only a successful save or explicit discard bypasses it.
pub(super) fn install(dialog: &adw::Dialog, state: impl Fn() -> Decision + 'static) {
    dialog.set_can_close(false);
    let confirming = Rc::new(Cell::new(false));
    let state = Rc::new(state);
    dialog.connect_close_attempt(move |dialog| {
        if confirming.get() {
            return;
        }
        match state() {
            Decision::Wait => {}
            Decision::Close => {
                dialog.force_close();
            }
            Decision::Confirm => {
                confirming.set(true);
                let resource = "preferences/dialogs/metadata.ui";
                let confirm: adw::AlertDialog = crate::ui_resource::object(
                    &crate::ui_resource::builder(resource),
                    resource,
                    "discard_changes",
                );
                let weak = dialog.downgrade();
                let confirming = confirming.clone();
                let state = state.clone();
                gtk::glib::spawn_future_local(async move {
                    let Some(dialog) = weak.upgrade() else { return };
                    let response = confirm.choose_future(Some(&dialog)).await;
                    confirming.set(false);
                    if response == "discard" && state() != Decision::Wait {
                        dialog.force_close();
                    }
                });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{Decision, decision};

    #[test]
    fn freequency_metadata_close_policy_prioritizes_active_operations_and_unsaved_changes() {
        assert_eq!(decision(false, false), Decision::Close);
        assert_eq!(decision(false, true), Decision::Confirm);
        assert_eq!(decision(true, false), Decision::Wait);
        assert_eq!(decision(true, true), Decision::Wait);
    }
}
