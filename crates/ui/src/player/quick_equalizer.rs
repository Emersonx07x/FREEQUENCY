//! Compact desktop controls over the same per-output equalizer used by the full editor.
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use adw::prelude::*;
use audio_processing::effects::BandLayout;
use gtk::glib;
use localization::tr;
use rufin_core::playback::PlaybackOwner;
use rufin_core::{EqEdit, EqPresetSummary, EqView};

use crate::player::equalizer::{EqualizerSurface, equalizer_preset_title};
use crate::shell::shell::Shell;

const BAND_COUNT: usize = 10;
const COMMIT_DELAY: Duration = Duration::from_millis(200);

// IDs, not localized names, identify the existing per-output presets.
// Vocal is intentionally included only if the backend actually supplies it.
const DOCK_PRESET_ORDER: &[(&str, &str)] = &[
    ("flat", "rufin-list-remove-symbolic"),
    ("full-bass", "rufin-audio-volume-high-symbolic"),
    ("full-treble", "freequency-eq-treble-symbolic"),
    ("vocal", "freequency-eq-vocal-symbolic"),
    ("rock", "freequency-eq-rock-symbolic"),
    ("pop", "freequency-eq-pop-symbolic"),
    ("", "rufin-sliders-vertical-symbolic"),
];
const PRESET_BUTTON_WIDTH: i32 = 32;
const PRESET_BUTTON_GAP: i32 = 3;

/// Keep the selection in the visible subset without changing the underlying
/// order. The last slot is reserved for an explicit overflow menu.
fn shortcut_indices(count: usize, selected: Option<usize>, width: i32) -> Vec<usize> {
    let capacity = ((width.max(0) + PRESET_BUTTON_GAP)
        / (PRESET_BUTTON_WIDTH + PRESET_BUTTON_GAP)).saturating_sub(1).max(0) as usize;
    let mut result: Vec<_> = (0..count.min(capacity)).collect();
    if let Some(selected) = selected.filter(|&index| index < count)
        && !result.contains(&selected)
        && let Some(last) = result.last_mut()
    {
        *last = selected;
        result.sort_unstable();
    }
    result
}

fn shortcut_selection(view: &EqView) -> Option<&str> {
    // A modified preset remains the core's save target, not its UI selection.
    if view.modified { None } else { view.preset_id.as_deref() }
}

fn preset_icon(id: &str) -> &'static str {
    DOCK_PRESET_ORDER.iter().find(|(key, _)| *key == id)
        .map_or("rufin-sliders-vertical-symbolic", |(_, icon)| *icon)
}

fn preset_label(item: &EqPresetSummary) -> String {
    if item.builtin { equalizer_preset_title(&item.name) } else { item.name.clone() }
}

fn shortcut_button(icon: &str) -> gtk::Button {
    gtk::Button::builder().icon_name(icon)
        .css_classes(["flat", "freequency-eq-preset"])
        .width_request(PRESET_BUTTON_WIDTH)
        .height_request(PRESET_BUTTON_WIDTH)
        .build()
}

struct PresetShortcuts {
    row: gtk::Box,
    buttons: Vec<gtk::Button>,
    more: gtk::Button,
    entries: RefCell<Vec<Option<String>>>,
    width: Cell<i32>,
}

impl PresetShortcuts {
    fn new() -> Self {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, PRESET_BUTTON_GAP);
        row.set_halign(gtk::Align::Center);
        let buttons: Vec<_> = (0..DOCK_PRESET_ORDER.len() + 1)
            .map(|_| {
                let button = shortcut_button("rufin-sliders-vertical-symbolic");
                button.set_visible(false);
                row.append(&button);
                button
            }).collect();
        let more = shortcut_button("freequency-eq-more-symbolic");
        let label = tr("More presets");
        more.set_tooltip_text(Some(&label));
        more.update_property(&[gtk::accessible::Property::Label(&label)]);
        row.append(&more);
        Self { row, buttons, more, entries: RefCell::new(Vec::new()), width: Cell::new(0) }
    }
}


fn supports_quick_layout(layout: BandLayout, count: usize) -> bool {
    layout == BandLayout::Classic10 && count == BAND_COUNT
}

fn frequency_label(frequency: f64) -> String {
    if frequency >= 1000.0 {
        format!("{}k", frequency / 1000.0)
    } else {
        format!("{frequency}")
    }
}

pub fn configure(button: &gtk::MenuButton, shell: &Rc<Shell>) {
    let weak = Rc::downgrade(shell);
    button.set_create_popup_func(move |button| {
        if let Some(shell) = weak.upgrade() {
            button.set_popover(Some(&popover(&shell)));
        }
    });
}

fn close_button(popover: &gtk::Popover) -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name("rufin-window-close-symbolic")
        .tooltip_text(tr("Close"))
        .css_classes(["flat", "circular"])
        .build();
    button.update_property(&[gtk::accessible::Property::Label(&tr("Close"))]);
    let weak = popover.downgrade();
    button.connect_clicked(move |_| {
        if let Some(popover) = weak.upgrade() {
            popover.popdown();
        }
    });
    button
}

fn scroller(width: i32) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Automatic)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .min_content_width(width)
        .propagate_natural_width(false)
        .propagate_natural_height(true)
        .max_content_height(440)
        .build()
}

fn popover(shell: &Rc<Shell>) -> gtk::Popover {
    let popover = gtk::Popover::builder()
        .autohide(true)
        .position(gtk::PositionType::Top)
        .css_classes(["freequency-quick-eq-popover"])
        .build();
    let stack = gtk::Stack::builder()
        .hhomogeneous(false)
        .vhomogeneous(false)
        .build();
    let quick = scroller(360);
    let advanced = scroller(420);
    // Construct the advanced surface only on request, and let its original map/unmap
    // lifecycle manage measurements, previews, persistence and device-specific profiles.
    let weak_shell = Rc::downgrade(shell);
    let weak_stack = stack.downgrade();
    let weak_advanced = advanced.downgrade();
    let open_advanced = move || {
        let (Some(shell), Some(stack), Some(advanced)) = (
            weak_shell.upgrade(), weak_stack.upgrade(), weak_advanced.upgrade(),
        ) else { return };
        if advanced.child().is_none() {
            advanced.set_child(Some(&EqualizerSurface::new(&shell).root));
        }
        stack.set_visible_child_name("advanced");
    };
    // Keep the power button and close button out of the scrolled gesture
    // area. This also keeps them accessible on shorter windows.
    let advanced_button = gtk::Button::with_label(&tr("Advanced"));
    advanced_button.connect_clicked(move |_| open_advanced());
    let (quick_page, quick_header, _, _) = QuickEditor::build(
        shell, close_button(&popover), Some(&quick), &advanced_button,
    );
    stack.add_named(&quick_page, Some("quick"));

    let advanced_page = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let back = gtk::Button::builder()
        .icon_name("rufin-go-previous-symbolic")
        .tooltip_text(tr("Back"))
        .css_classes(["flat", "circular"])
        .build();
    back.update_property(&[gtk::accessible::Property::Label(&tr("Back"))]);
    let weak_stack = stack.downgrade();
    back.connect_clicked(move |_| {
        if let Some(stack) = weak_stack.upgrade() {
            stack.set_visible_child_name("quick");
        }
    });
    let title = gtk::Label::new(Some(&tr("Equalizer")));
    title.add_css_class("heading");
    title.set_hexpand(true);
    header.append(&back);
    header.append(&title);
    header.append(&close_button(&popover));
    advanced_page.append(&header);
    advanced_page.append(&advanced);
    stack.add_named(&advanced_page, Some("advanced"));
    stack.set_visible_child_name("quick");
    popover.set_child(Some(&stack));

    // Keep both pages above the bar, inside the application's vertical space.
    let weak_header = header.downgrade();
    let weak_quick_header = quick_header.downgrade();
    let weak_stack = stack.downgrade();
    popover.connect_show(move |popover| {
        let Some(stack) = weak_stack.upgrade() else { return };
        let Some(button) = popover.parent() else { return };
        let Some(bounds) = button.root().and_then(|root| button.compute_bounds(&root)) else {
            return;
        };
        let height = gtk::Orientation::Vertical;
        let frame = popover.measure(height, -1).1 - stack.measure(height, -1).1;
        let room = (bounds.y() as i32 - frame).max(1);
        let quick_header_height = weak_quick_header.upgrade().map_or(0, |h| h.measure(height, -1).1 + 16);
        quick.set_max_content_height((room - quick_header_height).max(1));
        let header_height = weak_header.upgrade().map_or(0, |h| h.measure(height, -1).1 + 6);
        advanced.set_max_content_height((room - header_height).max(1));
    });
    // Keep the selected page across dismissals, like Playback Settings. In particular,
    // an advanced preset dialog may hide and reopen this popover.
    popover
}

/// A compact view of the same editor: the dock constructs it only on first
/// expansion. Presets and the complete editor remain available from More.
pub(super) fn dock_editor(
    shell: &Rc<Shell>,
    expand: gtk::Button,
) -> (gtk::Box, Rc<dyn Fn()>, Rc<dyn Fn(bool)>) {
    let more = gtk::MenuButton::builder()
        .icon_name("rufin-applications-system-symbolic")
        .tooltip_text(tr("Advanced"))
        .css_classes(["flat", "circular"])
        .build();
    more.update_property(&[gtk::accessible::Property::Label(&tr("Advanced"))]);
    configure(&more, shell);
    let (root, _, refresh, presentation) = QuickEditor::build(shell, expand, None, &more);
    (root, refresh, presentation)
}

struct Fader {
    scale: gtk::Scale,
    frequency: gtk::Label,
    value: gtk::Label,
}

struct QuickEditor {
    owner: Arc<PlaybackOwner>,
    compact: Cell<bool>,
    dock: bool,
    runtime: tokio::runtime::Handle,
    feedback: Rc<crate::widgets::feedback::ControlFeedbackState>,
    view: RefCell<EqView>,
    syncing: Cell<bool>,
    preset_busy: Cell<bool>,
    enabled: gtk::ToggleButton,
    presets: gtk::DropDown,
    names: gtk::StringList,
    items: RefCell<Vec<EqPresetSummary>>,
    preset_modified: gtk::Label,
    shortcuts: Option<PresetShortcuts>,
    restore_preset: gtk::Button,
    fader_row: gtk::Box,
    faders: Vec<Fader>,
    reset: gtk::Button,
    gain: gtk::Label,
    status: gtk::Label,
    error: gtk::Label,
    listener: RefCell<Option<glib::JoinHandle<()>>>,
    pending: RefCell<Option<(String, glib::SourceId)>>,
}

impl Drop for QuickEditor {
    fn drop(&mut self) {
        if let Some(listener) = self.listener.get_mut().take() {
            listener.abort();
        }
        // Unmap normally commits pending changes. If the widget is destroyed before
        // unmap, still persist a successful preview to its original output.
        if let Some((output, source)) = self.pending.get_mut().take() {
            source.remove();
            let owner = self.owner.clone();
            let _task = self.runtime.spawn(async move { owner.commit_equalizer(output).await });
        }
    }
}

impl QuickEditor {
    fn build(
        shell: &Rc<Shell>,
        close: gtk::Button,
        scroller: Option<&gtk::ScrolledWindow>,
        advanced: &impl IsA<gtk::Widget>,
    ) -> (gtk::Box, gtk::Box, Rc<dyn Fn()>, Rc<dyn Fn(bool)>) {
        let compact = scroller.is_none();
        let root = gtk::Box::new(gtk::Orientation::Vertical, if compact { 2 } else { 8 });
        root.add_css_class("freequency-quick-eq");
        if compact {
            root.add_css_class("freequency-dock-eq");
        }
        let header = gtk::Box::new(gtk::Orientation::Horizontal, if compact { 3 } else { 8 });
        let title = gtk::Label::new(Some(&tr(if compact { "EQ" } else { "Equalizer" })));
        title.set_tooltip_text(Some(&tr("Equalizer")));
        title.add_css_class("heading");
        title.set_xalign(0.0);
        title.set_hexpand(true);
        header.append(&title);
        // Native button activation (click, touch, Space/Enter) avoids GtkSwitch's
        // competing slide/click gestures in the compact popover.
        let enabled = gtk::ToggleButton::builder()
            .valign(gtk::Align::Center)
            .label(tr("Off"))
            .css_classes(["pill", "quick-eq-power"])
            .build();
        enabled.set_tooltip_text(Some(&tr("Equalizer")));
        enabled.update_property(&[gtk::accessible::Property::Label(&tr("Equalizer"))]);
        header.append(&enabled);
        if compact {
            header.append(advanced);
        }
        header.append(&close);
        root.append(&header);
        let content = gtk::Box::new(gtk::Orientation::Vertical, if compact { 2 } else { 8 });
        if let Some(scroller) = scroller {
            scroller.set_child(Some(&content));
            root.append(scroller);
        } else {
            root.append(&content);
        }

        let preset_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        preset_row.append(&gtk::Label::new(Some(&tr("Saved preset"))));
        let names = gtk::StringList::new(&[]);
        let presets = gtk::DropDown::new(Some(names.clone()), None::<gtk::Expression>);
        presets.set_hexpand(true);
        presets.update_property(&[gtk::accessible::Property::Label(&tr("Saved preset"))]);
        crate::widgets::interactions::keep_parent_grab_for_dropdown(&presets);
        preset_row.append(&presets);
        let preset_modified = gtk::Label::new(Some("*"));
        preset_modified.add_css_class("quick-eq-value");
        preset_modified.set_tooltip_text(Some(&tr("Preset modified")));
        preset_modified.update_property(&[gtk::accessible::Property::Label(&tr("Preset modified"))]);
        preset_row.append(&preset_modified);
        preset_row.set_visible(!compact);
        content.append(&preset_row);
        let shortcuts = compact.then(PresetShortcuts::new);
        let shortcut_host = shortcuts.as_ref().map(|shortcuts| {
            let host = crate::widgets::layout::width_allocation_owner(&shortcuts.row, |_| {});
            content.append(&host);
            host
        });

        let fader_row = gtk::Box::new(gtk::Orientation::Horizontal, 1);
        fader_row.set_homogeneous(true);
        fader_row.add_css_class("freequency-quick-eq-bands");
        let mut faders = Vec::with_capacity(BAND_COUNT);
        for index in 0..BAND_COUNT {
            let column = gtk::Box::new(gtk::Orientation::Vertical, if compact { 0 } else { 4 });
            let value = gtk::Label::new(None);
            value.add_css_class("quick-eq-value");
            let scale = gtk::Scale::with_range(gtk::Orientation::Vertical, -24.0, 12.0, 0.1);
            scale.set_inverted(true);
            scale.set_draw_value(false);
            scale.set_round_digits(1);
            scale.set_size_request(-1, 105);
            scale.set_vexpand(true);
            scale.set_hexpand(true);
            scale.add_css_class("quick-eq-scale");
            // The real engine's graphic range is -24..+12 dB, not a symmetric
            // range. GTK positions this reference at the actual 0 dB gain.
            scale.add_mark(0.0, gtk::PositionType::Left, (index == 0 && !compact).then_some("0"));
            let frequency = gtk::Label::new(None);
            frequency.add_css_class("quick-eq-frequency");
            value.set_visible(!compact);
            column.append(&value);
            column.append(&scale);
            column.append(&frequency);
            fader_row.append(&column);
            faders.push(Fader { scale, frequency, value });
        }
        content.append(&fader_row);

        let status = gtk::Label::new(None);
        status.set_wrap(true);
        status.set_xalign(0.0);
        status.add_css_class("dim-label");
        content.append(&status);
        let gain = gtk::Label::new(None);
        gain.set_xalign(0.0);
        gain.add_css_class("dim-label");
        gain.set_visible(!compact);
        content.append(&gain);
        let error = gtk::Label::new(None);
        error.set_wrap(true);
        error.set_xalign(0.0);
        error.add_css_class("error");
        content.append(&error);

        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let reset = gtk::Button::with_label(&tr("Reset bands"));
        reset.set_halign(gtk::Align::Start);
        footer.append(&reset);
        let restore_preset = gtk::Button::from_icon_name("rufin-edit-undo-symbolic");
        let restore_label = tr("Restore original preset");
        restore_preset.set_tooltip_text(Some(&restore_label));
        restore_preset.update_property(&[gtk::accessible::Property::Label(&restore_label)]);
        restore_preset.set_visible(false);
        footer.append(&restore_preset);
        if !compact {
            advanced.set_hexpand(true);
            advanced.set_halign(gtk::Align::End);
            footer.append(advanced);
        }
        footer.set_visible(!compact);
        content.append(&footer);

        let owner = shell.products.playback.clone();
        let view = owner.equalizer_view(String::new());
        let editor = Rc::new(Self {
            owner,
            compact: Cell::new(compact),
            dock: compact,
            runtime: shell.products.runtime.clone(),
            feedback: shell.player_ui.control_feedback.clone(),
            view: RefCell::new(view.clone()),
            syncing: Cell::new(false),
            preset_busy: Cell::new(false),
            enabled, presets, names, items: RefCell::new(Vec::new()), preset_modified,
            shortcuts, restore_preset,
            fader_row, faders, reset, gain, status, error,
            listener: RefCell::new(None),
            pending: RefCell::new(None),
        });
        editor.connect();
        if let Some(host) = shortcut_host.as_ref() {
            let weak = Rc::downgrade(&editor);
            host.set_width_callback(Some(Rc::new(move |width| {
                let Some(editor) = weak.upgrade() else { return };
                let Some(shortcuts) = editor.shortcuts.as_ref() else { return };
                if shortcuts.width.replace(width) != width {
                    editor.refresh_shortcuts(&editor.view.borrow());
                }
            })));
        }
        editor.refresh(view);
        let weak = Rc::downgrade(&editor);
        let weak_window = shell.chrome.window.downgrade();
        root.connect_map(move |root| {
            if let Some(editor) = weak.upgrade() {
                if !editor.dock || (super::widget_can_render(root)
                    && weak_window.upgrade().is_some_and(|window| super::widget_can_render(&window))) {
                    editor.subscribe();
                }
            }
        });
        let weak = Rc::downgrade(&editor);
        root.connect_unmap(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.suspend();
            }
        });
        // The dock lives on a native window which may be minimized without
        // unmapping every child. Reuse its existing surface-event refresh.
        let weak = Rc::downgrade(&editor);
        let weak_root = root.downgrade();
        let weak_window = shell.chrome.window.downgrade();
        let refresh: Rc<dyn Fn()> = Rc::new(move || {
            let (Some(editor), Some(root)) = (weak.upgrade(), weak_root.upgrade()) else { return };
            if super::widget_can_render(&root)
                && weak_window.upgrade().is_some_and(|window| super::widget_can_render(&window)) {
                editor.subscribe();
            } else {
                editor.suspend();
            }
        });
        // Same widget, faders and owner subscription in both dock modes.
        // Commit/suspend still belongs to the root's map/unmap lifecycle.
        let weak = Rc::downgrade(&editor);
        let weak_root = root.downgrade();
        let weak_preset = preset_row.downgrade();
        let weak_footer = footer.downgrade();
        let weak_title = title.downgrade();
        let weak_shortcuts = shortcut_host.as_ref().map(|host| host.downgrade());
        let presentation: Rc<dyn Fn(bool)> = Rc::new(move |expanded| {
            let (Some(editor), Some(root), Some(preset_row), Some(footer)) =
                (weak.upgrade(), weak_root.upgrade(), weak_preset.upgrade(), weak_footer.upgrade())
            else { return };
            if !editor.dock || editor.compact.replace(!expanded) == !expanded {
                return;
            }
            if expanded {
                root.add_css_class("freequency-dock-instrument-expanded");
            } else {
                root.remove_css_class("freequency-dock-instrument-expanded");
            }
            root.set_spacing(if expanded { 8 } else { 2 });
            preset_row.set_visible(expanded);
            footer.set_visible(expanded);
            if let Some(title) = weak_title.upgrade() {
                title.set_text(&tr(if expanded { "Equalizer" } else { "EQ" }));
            }
            if let Some(host) = weak_shortcuts.as_ref().and_then(|host| host.upgrade()) {
                host.set_visible(!expanded);
            }
            for fader in &editor.faders {
                fader.value.set_visible(expanded);
            }
            editor.refresh(editor.owner.equalizer_view(String::new()));
        });
        // The root owns the UI projection; every signal callback refers to it weakly.
        let _ = root.add_weak_ref_notify_local(move || drop(editor));
        (root, header, refresh, presentation)
    }

    fn suspend(&self) {
        self.commit_pending();
        if let Some(listener) = self.listener.borrow_mut().take() {
            listener.abort();
        }
    }

    fn subscribe(self: &Rc<Self>) {
        if self.listener.borrow().is_some() {
            return;
        }
        let subscription = self.owner.clone().subscribe_equalizer(String::new());
        self.refresh(self.owner.equalizer_view(String::new()));
        let weak = Rc::downgrade(self);
        *self.listener.borrow_mut() = Some(glib::spawn_future_local(async move {
            while let Ok(view) = subscription.next().await {
                let Some(editor) = weak.upgrade() else { break };
                editor.refresh(view);
            }
        }));
    }

    fn run<T, E>(&self, future: impl Future<Output = Result<T, E>> + Send + 'static)
    where
        T: Send + 'static,
        E: std::fmt::Display + Send + 'static,
    {
        let task = self.runtime.spawn(async move { future.await.map(|_| ()).map_err(|err| err.to_string()) });
        let feedback = self.feedback.clone();
        glib::spawn_future_local(async move {
            match task.await {
                Ok(Ok(())) => {}
                Ok(Err(error)) => feedback.show_feedback_toast(error),
                Err(error) => feedback.show_feedback_toast(error.to_string()),
            }
        });
    }

    fn connect(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.enabled.connect_toggled(move |button| {
            if let Some(editor) = weak.upgrade() {
                editor.edit(EqEdit::Enabled { value: button.is_active() }, false, false);
            }
        });
        let weak = Rc::downgrade(self);
        self.presets.connect_selected_notify(move |dropdown| {
            let Some(editor) = weak.upgrade() else { return };
            let Some(output) = editor.edit_output(false) else { return };
            let preset = match dropdown.selected() {
                0 => None,
                index => {
                    let Some(item) = editor.items.borrow().get((index - 1) as usize).cloned() else { return };
                    Some(item.id)
                }
            };
            editor.select_preset(output, preset);
        });
        if let Some(shortcuts) = self.shortcuts.as_ref() {
            for (index, button) in shortcuts.buttons.iter().enumerate() {
                let weak = Rc::downgrade(self);
                button.connect_clicked(move |_| {
                    let Some(editor) = weak.upgrade() else { return };
                    let Some(output) = editor.edit_output(false) else { return };
                    let Some(preset) = editor.shortcuts.as_ref()
                        .and_then(|shortcuts| shortcuts.entries.borrow().get(index).cloned())
                    else { return };
                    editor.select_preset(output, preset);
                });
            }
            let weak = Rc::downgrade(self);
            shortcuts.more.connect_clicked(move |button| {
                if let Some(editor) = weak.upgrade() {
                    editor.open_presets(button.upcast_ref());
                }
            });
            let weak = Rc::downgrade(self);
            crate::widgets::interactions::install_control_context_menu(
                &shortcuts.more, Rc::new(move |target, _| {
                    if let Some(editor) = weak.upgrade() {
                        editor.open_presets(target);
                    }
                }),
            );
        }
        let weak = Rc::downgrade(self);
        self.restore_preset.connect_clicked(move |_| {
            let Some(editor) = weak.upgrade() else { return };
            let Some(output) = editor.edit_output(false) else { return };
            let id = editor.view.borrow().preset_id.clone();
            if id.is_some() {
                editor.select_preset(output, id);
            }
        });
        for (index, fader) in self.faders.iter().enumerate() {
            let weak = Rc::downgrade(self);
            fader.scale.connect_value_changed(move |scale| {
                if let Some(editor) = weak.upgrade() {
                    editor.edit(EqEdit::BandGain { index: index as u32, value: scale.value() }, true, true);
                }
            });
        }
        let weak = Rc::downgrade(self);
        self.reset.connect_clicked(move |button| {
            let Some(editor) = weak.upgrade() else { return };
            let Some(output) = editor.edit_output(true) else { return };
            let dialog = adw::AlertDialog::builder()
                .heading(tr("Reset bands?"))
                .body(tr("Set all band gains to 0 dB. Other equalizer settings are kept."))
                .build();
            dialog.add_response("cancel", &tr("Cancel"));
            dialog.add_response("reset", &tr("Reset"));
            dialog.set_response_appearance("reset", adw::ResponseAppearance::Destructive);
            dialog.set_default_response(Some("cancel"));
            dialog.set_close_response("cancel");
            crate::widgets::popup::hide_popover_while_open(&dialog, button);
            let weak = Rc::downgrade(&editor);
            dialog.choose(Some(button), None::<&gtk::gio::Cancellable>, move |response| {
                let Some(editor) = weak.upgrade() else { return };
                if response == "reset" && editor.edit_output(true).as_deref() == Some(output.as_str()) {
                    editor.edit(EqEdit::Flatten, true, false);
                }
            });
        });
    }

    fn select_preset(self: &Rc<Self>, output: String, preset: Option<String>) {
        self.commit_pending();
        self.preset_busy.set(true);
        self.refresh(self.owner.equalizer_view(String::new()));
        let owner = self.owner.clone();
        // Selection does not change Enabled. The core keeps the draft separately
        // from a saved selection, including while the processing is bypassed.
        let task = self.runtime.spawn(async move { owner.select_equalizer_preset(output, preset).await });
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let result = task.await;
            let Some(editor) = weak.upgrade() else { return };
            editor.preset_busy.set(false);
            editor.refresh(editor.owner.equalizer_view(String::new()));
            match result {
                Ok(Ok(())) => {}
                Ok(Err(error)) => editor.feedback.show_feedback_toast(error.to_string()),
                Err(error) => editor.feedback.show_feedback_toast(error.to_string()),
            }
        });
    }

    fn open_presets(self: &Rc<Self>, target: &gtk::Widget) {
        let Some(output) = self.edit_output(false) else { return };
        let view = self.view.borrow();
        let selected = shortcut_selection(&view);
        let menu = crate::widgets::interactions::ContextMenuSurface::new(target, "eq-presets", None);
        let items = self.items.borrow();
        for (id, label) in items.iter().map(|item| (Some(item.id.clone()), preset_label(item)))
            .chain(std::iter::once((None, tr("Custom"))))
        {
            let chosen = selected == id.as_deref();
            let weak = Rc::downgrade(self);
            let captured_output = output.clone();
            menu.append_fixed_choice(&label, chosen, move || {
                let Some(editor) = weak.upgrade() else { return };
                if editor.edit_output(false).as_deref() == Some(captured_output.as_str()) {
                    editor.select_preset(captured_output.clone(), id.clone());
                }
            });
        }
        menu.popup();
    }

    fn refresh_shortcuts(&self, view: &EqView) {
        let Some(shortcuts) = self.shortcuts.as_ref() else { return };
        let items = self.items.borrow();
        let selected = shortcut_selection(view);
        let editable = !view.cast && view.unavailable.is_none() && !self.preset_busy.get();
        let mut entries: Vec<Option<String>> = DOCK_PRESET_ORDER.iter().filter_map(|(id, _)| {
            if id.is_empty() { Some(None) }
            else { items.iter().find(|item| item.id == *id).map(|item| Some(item.id.clone())) }
        }).collect();
        // A selected custom-named or non-default built-in preset is a first-class
        // temporary shortcut. Never change the underlying saved order.
        if let Some(id) = selected
            && !entries.iter().any(|entry| entry.as_deref() == Some(id))
            && items.iter().any(|item| item.id == id)
        {
            entries.push(Some(id.to_owned()));
        }
        let selected_index = entries.iter().position(|entry| entry.as_deref() == selected);
        let shown = shortcut_indices(entries.len(), selected_index, shortcuts.width.get());
        for (index, button) in shortcuts.buttons.iter().enumerate() {
            let Some(id) = entries.get(index) else {
                button.set_visible(false);
                continue;
            };
            let chosen = id.as_deref() == selected;
            let name = id.as_ref().and_then(|id| items.iter().find(|item| &item.id == id))
                .map_or_else(|| tr("Custom"), preset_label);
            let hint = if chosen { format!("{name} · {}", tr(if view.enabled { "On" } else { "Off" })) }
                else { name.clone() };
            let icon = preset_icon(id.as_deref().unwrap_or(""));
            if button.icon_name().as_deref() != Some(icon) { button.set_icon_name(icon); }
            if button.tooltip_text().as_deref() != Some(hint.as_str()) {
                button.set_tooltip_text(Some(&hint));
                button.update_property(&[gtk::accessible::Property::Label(&hint)]);
            }
            for (class, active) in [("preset-selected", chosen && view.enabled),
                ("preset-bypassed", chosen && !view.enabled)] {
                if active { button.add_css_class(class); } else { button.remove_css_class(class); }
            }
            button.set_sensitive(editable);
            button.set_visible(shown.contains(&index));
        }
        shortcuts.more.set_sensitive(editable);
        // With room for only the overflow, preserve the selected preset's name.
        let more_label = if selected_index.is_some_and(|index| !shown.contains(&index)) {
            let name = selected.and_then(|id| items.iter().find(|item| item.id == id))
                .map_or_else(|| tr("Custom"), preset_label);
            format!("{} · {name} · {}", tr("More presets"), tr(if view.enabled { "On" } else { "Off" }))
        } else { tr("More presets") };
        let more_selected = selected_index.is_some_and(|index| !shown.contains(&index));
        for (class, active) in [("preset-selected", more_selected && view.enabled),
            ("preset-bypassed", more_selected && !view.enabled)] {
            if active { shortcuts.more.add_css_class(class); }
            else { shortcuts.more.remove_css_class(class); }
        }
        if shortcuts.more.tooltip_text().as_deref() != Some(more_label.as_str()) {
            shortcuts.more.set_tooltip_text(Some(&more_label));
            shortcuts.more.update_property(&[gtk::accessible::Property::Label(&more_label)]);
        }
        *shortcuts.entries.borrow_mut() = entries;
    }

    fn classic(view: &EqView) -> bool {
        supports_quick_layout(view.profile.layout, view.profile.bands.len())
    }

    // The quick editor only edits the current local output. Reject stale controls when
    // the active device/layout changes before the projection has received its next view.
    fn edit_output(self: &Rc<Self>, require_classic: bool) -> Option<String> {
        if self.syncing.get() || self.preset_busy.get() {
            return None;
        }
        let current = self.owner.equalizer_view(String::new());
        let same_output = current.output == self.view.borrow().output;
        if !same_output || current.cast || current.unavailable.is_some()
            || (require_classic && !Self::classic(&current))
        {
            self.refresh(current);
            return None;
        }
        Some(current.output)
    }

    fn edit(self: &Rc<Self>, edit: EqEdit, require_classic: bool, deferred: bool) {
        let Some(output) = self.edit_output(require_classic) else { return };
        if let Err(error) = self.owner.preview_equalizer(output.clone(), edit) {
            self.feedback.show_feedback_toast(error.to_string());
            self.refresh(self.owner.equalizer_view(String::new()));
            return;
        }
        self.refresh(self.owner.equalizer_view(String::new()));
        if deferred {
            self.defer_commit(output);
        } else {
            self.commit_pending();
            self.commit(output);
        }
    }

    fn defer_commit(self: &Rc<Self>, output: String) {
        let pending = self.pending.borrow_mut().take();
        if let Some((previous, source)) = pending {
            source.remove();
            if previous != output {
                self.commit(previous);
            }
        }
        let weak = Rc::downgrade(self);
        let source = glib::timeout_add_local_once(COMMIT_DELAY, move || {
            if let Some(editor) = weak.upgrade() {
                let pending = editor.pending.borrow_mut().take();
                if let Some((output, _)) = pending {
                    editor.commit(output);
                }
            }
        });
        *self.pending.borrow_mut() = Some((output, source));
    }

    fn commit_pending(&self) {
        let pending = self.pending.borrow_mut().take();
        if let Some((output, source)) = pending {
            source.remove();
            self.commit(output);
        }
    }

    fn commit(&self, output: String) {
        let owner = self.owner.clone();
        self.run(async move { owner.commit_equalizer(output).await });
    }

    fn refresh(&self, view: EqView) {
        let output_changed = view.output != self.view.borrow().output;
        if output_changed {
            self.commit_pending();
        }
        self.syncing.set(true);
        let available = !view.cast && view.unavailable.is_none();
        let editable = available && !self.preset_busy.get();
        let classic = Self::classic(&view);
        self.enabled.set_active(view.enabled);
        self.enabled.set_label(&tr(if view.enabled { "On" } else { "Off" }));
        self.enabled.set_sensitive(editable);
        self.presets.set_sensitive(editable);
        self.reset.set_sensitive(editable && classic);
        {
            let items = self.owner.equalizer_presets();
            if *self.items.borrow() != items || self.names.n_items() == 0 {
                let names = std::iter::once(tr("Custom")).chain(items.iter().map(|preset| {
                    if preset.builtin { equalizer_preset_title(&preset.name) } else { preset.name.clone() }
                })).collect::<Vec<_>>();
                self.names.splice(0, self.names.n_items(), &names.iter().map(String::as_str).collect::<Vec<_>>());
                *self.items.borrow_mut() = items;
            }
            let selected = self.items.borrow().iter()
                .position(|preset| Some(preset.id.as_str()) == shortcut_selection(&view))
                .map_or(0, |index| index as u32 + 1);
            self.presets.set_selected(selected);
            self.preset_modified.set_visible(view.preset_id.is_some() && view.modified);
        }
        self.restore_preset.set_visible(view.preset_id.is_some() && view.modified);
        self.restore_preset.set_sensitive(editable);
        self.refresh_shortcuts(&view);
        self.fader_row.set_visible(classic && !self.compact.get());
        if classic {
            for (fader, band) in self.faders.iter().zip(&view.profile.bands) {
                let frequency = band.frequency_hz;
                fader.frequency.set_text(&frequency_label(frequency));
                fader.value.set_text(&format!("{:+.1}", band.gain_db));
                fader.scale.set_value(band.gain_db);
                let title = format!("{frequency} Hz");
                fader.scale.update_property(&[gtk::accessible::Property::Label(&title)]);
                fader.scale.set_tooltip_text(Some(&format!("{title}: {:+.1} dB", band.gain_db)));
                fader.scale.set_sensitive(editable && band.enabled
                    && view.sample_rate.is_none_or(|rate| frequency < rate as f64 / 2.0));
            }
        }
        let status = if view.cast {
            tr("Use the advanced equalizer while casting")
        } else if let Some(reason) = &view.unavailable {
            reason.clone()
        } else if !classic {
            tr("This band layout is available in the advanced equalizer")
        } else {
            format!("{}: −24 / +12", tr("Gain · dB"))
        };
        self.status.set_text(&status);
        self.status.set_visible(!self.compact.get() || !available || !classic);
        self.gain.set_visible(!self.compact.get() && available);
        self.gain.set_text(&format!("{}: {:+.1} dB", tr("Output gain"),
            if view.enabled { view.preamp_db } else { 0.0 }));
        self.error.set_visible(view.error.is_some());
        self.error.set_text(view.error.as_deref().unwrap_or_default());
        *self.view.borrow_mut() = view;
        self.syncing.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_editor_does_not_convert_other_profiles() {
        assert!(supports_quick_layout(BandLayout::Classic10, 10));
        assert!(!supports_quick_layout(BandLayout::Classic10, 9));
        assert!(!supports_quick_layout(BandLayout::Bands18, 18));
        assert!(!supports_quick_layout(BandLayout::Bands31, 31));
        assert!(!supports_quick_layout(BandLayout::Parametric, 10));
    }

    #[test]
    fn frequency_labels_reflect_backend_frequencies() {
        assert_eq!(frequency_label(60.0), "60");
        assert_eq!(frequency_label(1000.0), "1k");
        assert_eq!(frequency_label(16000.0), "16k");
    }

    #[test]
    fn freequency_dock_preset_shortcuts_fit_and_prioritize_selection() {
        for width in 0..=600 {
            for count in 0..=8 {
                for selected in 0..count {
                    let visible = shortcut_indices(count, Some(selected), width);
                    let capacity = ((width + PRESET_BUTTON_GAP)
                        / (PRESET_BUTTON_WIDTH + PRESET_BUTTON_GAP)).saturating_sub(1).max(0) as usize;
                    assert!(visible.len() <= capacity);
                    assert!(visible.windows(2).all(|pair| pair[0] < pair[1]));
                    assert!(visible.iter().all(|index| *index < count));
                    if capacity > 0 { assert!(visible.contains(&selected)); }
                }
            }
        }
        assert_eq!(shortcut_indices(7, Some(6), 102), vec![0, 6]);
        assert_eq!(shortcut_indices(7, None, 102), vec![0, 1]);
    }
}
