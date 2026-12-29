//! A bounded, event-driven restoration of the existing GTK scene after Windows
//! has mapped or unminimized it. Never rebuild the player or change DSP/session state.

#[derive(Default)]
struct RestoreTransitions {
    mapped_before: bool,
    minimized: bool,
}

impl RestoreTransitions {
    /// The first map uses GTK's ordinary initial presentation; a remap needs
    /// a fresh scene even if the window dimensions have not changed.
    fn mapped(&mut self) -> bool {
        std::mem::replace(&mut self.mapped_before, true)
    }

    fn native_state(&mut self, minimized: bool) -> bool {
        std::mem::replace(&mut self.minimized, minimized) && !minimized
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use super::RestoreTransitions;
    use crate::shell::shell::Shell;
    use adw::prelude::*;
    use gtk::{gdk, glib};
    use std::cell::RefCell;
    use std::rc::Rc;

    pub(in crate::shell::player::desktop) fn request_foreground(window: &gtk::ApplicationWindow) {
        if !window.is_mapped() {
            return;
        }
        let Some(surface) = window
            .surface()
            .and_then(|surface| surface.downcast::<gdk4_win32::Win32Surface>().ok())
        else {
            return;
        };
        if !desktop_integration::request_window_foreground(surface.handle().0) {
            tracing::debug!("Windows did not grant foreground activation for tray restore");
        }
    }

    fn cancel(shell: &Shell) {
        if let Some(tick) = shell.desktop.restore_frame.borrow_mut().take() {
            tick.remove();
        }
    }

    fn minimized(window: &gtk::ApplicationWindow) -> bool {
        window
            .surface()
            .and_then(|surface| surface.dynamic_cast::<gdk::Toplevel>().ok())
            .is_some_and(|surface| surface.state().contains(gdk::ToplevelState::MINIMIZED))
    }

    /// Child snapshots may remain cached even when the root is invalidated.
    /// Visit only currently mapped widgets; leave hidden pages and media alone.
    fn redraw_mapped_tree(root: &gtk::Widget) {
        if !root.is_mapped() {
            return;
        }
        root.queue_draw();
        let mut child = root.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            redraw_mapped_tree(&widget);
        }
    }

    fn schedule(shell: &Rc<Shell>) {
        let window = &shell.chrome.window;
        if shell.quitting.get()
            || !window.is_mapped()
            || minimized(window)
            || shell.desktop.restore_frame.borrow().is_some()
        {
            return;
        }
        // Re-enter the existing adaptive allocation owner, not a new layout,
        // even when the restored allocation is identical to the previous one.
        shell.resume_sidebar_navigation_restore();
        shell.update_layout();
        window.queue_draw();
        let weak = Rc::downgrade(shell);
        let tick = window.add_tick_callback(move |window, _| {
            let Some(shell) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            shell.desktop.restore_frame.borrow_mut().take();
            if !shell.quitting.get() && window.is_mapped() && !minimized(window) {
                shell.update_layout();
                redraw_mapped_tree(window.upcast_ref());
                if let Some(surface) = window.surface() {
                    surface.queue_render();
                }
            }
            glib::ControlFlow::Break
        });
        shell.desktop.restore_frame.replace(Some(tick));
    }

    fn attach(shell: &Rc<Shell>, transitions: &Rc<RefCell<RestoreTransitions>>) {
        let Some(surface) = shell.chrome.window.surface()
            .and_then(|surface| surface.dynamic_cast::<gdk::Toplevel>().ok())
        else {
            return;
        };
        transitions.borrow_mut().minimized = surface.state().contains(gdk::ToplevelState::MINIMIZED);
        let state = Rc::clone(transitions);
        let weak = Rc::downgrade(shell);
        surface.connect_state_notify(move |surface| {
            let Some(shell) = weak.upgrade() else { return };
            if shell.chrome.window.surface()
                .and_then(|surface| surface.dynamic_cast::<gdk::Toplevel>().ok())
                .as_ref() != Some(surface)
            {
                return;
            }
            let minimized = surface.state().contains(gdk::ToplevelState::MINIMIZED);
            if state.borrow_mut().native_state(minimized) {
                schedule(&shell);
            } else if minimized {
                shell.prepare_sidebar_navigation_restore();
                cancel(&shell);
            }
        });
    }

    pub(in crate::shell::player::desktop) fn install(shell: &Rc<Shell>) {
        let transitions = Rc::new(RefCell::new(RestoreTransitions {
            mapped_before: shell.chrome.window.is_mapped(),
            ..Default::default()
        }));
        if shell.chrome.window.is_realized() {
            attach(shell, &transitions);
        }
        let state = Rc::clone(&transitions);
        let weak = Rc::downgrade(shell);
        shell.chrome.window.connect_realize(move |_| {
            if let Some(shell) = weak.upgrade() {
                attach(&shell, &state);
            }
        });
        let weak = Rc::downgrade(shell);
        shell.chrome.window.connect_map(move |_| {
            if transitions.borrow_mut().mapped()
                && let Some(shell) = weak.upgrade()
            {
                schedule(&shell);
            }
        });
        // A native fullscreen exit can also leave the same allocated size
        // or an incomplete scene. This is independent of the fullscreen action.
        let weak = Rc::downgrade(shell);
        shell.chrome.window.connect_notify_local(Some("fullscreened"), move |window, _| {
            if !window.is_fullscreen()
                && let Some(shell) = weak.upgrade()
            {
                schedule(&shell);
            }
        });
        let weak = Rc::downgrade(shell);
        shell.chrome.window.connect_unmap(move |_| {
            if let Some(shell) = weak.upgrade() {
                cancel(&shell);
            }
        });
    }
}

#[cfg(target_os = "windows")]
pub(super) use windows::{install, request_foreground};

#[cfg(test)]
mod tests {
    use super::RestoreTransitions;

    #[test]
    fn freequency_window_restore_first_map_is_not_a_remap() {
        let mut transitions = RestoreTransitions::default();
        assert!(!transitions.mapped());
        assert!(transitions.mapped());
        assert!(transitions.mapped());
    }

    #[test]
    fn freequency_window_restore_native_transition_only_when_unminimized() {
        let mut transitions = RestoreTransitions::default();
        assert!(!transitions.native_state(false));
        assert!(!transitions.native_state(true));
        assert!(!transitions.native_state(true));
        assert!(transitions.native_state(false));
        assert!(!transitions.native_state(false));
        assert!(!transitions.native_state(true));
        assert!(transitions.native_state(false));
    }
}
