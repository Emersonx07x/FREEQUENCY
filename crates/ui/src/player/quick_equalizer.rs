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
const MAX_PINNED_PRESETS: usize = DOCK_PRESET_ORDER.len();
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

/// Project only real preset IDs. A missing default (e.g. Vocal) is not a
/// synthetic curve. An explicit empty list is distinct from following defaults.
fn ordered_shortcuts(configured: Option<&[String]>, available: &[EqPresetSummary]) -> Vec<String> {
    let wanted: Vec<&str> = configured.map_or_else(
        || DOCK_PRESET_ORDER.iter().map(|(id, _)| *id).collect(),
        |ids| ids.iter().map(String::as_str).collect(),
    );
    let mut order = Vec::new();
    for id in wanted {
        if order.len() == MAX_PINNED_PRESETS { break; }
        if (id.is_empty() || available.iter().any(|item| item.id == id))
            && !order.iter().any(|prior| prior == id)
        {
            order.push(id.to_owned());
        }
    }
    order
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

// One non-interactive caption in the compact header, independent of the
// hovered slot. A short grace period avoids flicker between adjacent buttons.
struct PresetHint {
    label: gtk::Label,
    pending: RefCell<Option<glib::SourceId>>,
}

impl PresetHint {
    fn new() -> Rc<Self> {
        let label = gtk::Label::new(None);
        label.add_css_class("freequency-eq-preset-hint");
        label.set_halign(gtk::Align::Fill);
        // Keep the caption clear of the power and expansion controls.
        label.set_margin_start(80);
        label.set_margin_end(80);
        label.set_valign(gtk::Align::Center);
        label.set_max_width_chars(14);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_can_target(false);
        label.set_visible(false);
        Rc::new(Self { label, pending: RefCell::new(None) })
    }

    fn cancel(&self) {
        if let Some(source) = self.pending.borrow_mut().take() { source.remove(); }
    }

    fn clear(&self) {
        self.cancel();
        self.label.set_visible(false);
    }

    fn enter(self: &Rc<Self>, text: String) {
        self.cancel();
        if self.label.is_visible() {
            self.label.set_text(&text);
            return;
        }
        let weak = Rc::downgrade(self);
        *self.pending.borrow_mut() = Some(glib::timeout_add_local_once(
            Duration::from_millis(250), move || {
                if let Some(hint) = weak.upgrade() {
                    hint.pending.borrow_mut().take();
                    hint.label.set_text(&text);
                    hint.label.set_visible(true);
                }
            },
        ));
    }

    fn leave(self: &Rc<Self>) {
        self.cancel();
        let weak = Rc::downgrade(self);
        *self.pending.borrow_mut() = Some(glib::timeout_add_local_once(
            Duration::from_millis(65), move || {
                if let Some(hint) = weak.upgrade() {
                    hint.pending.borrow_mut().take();
                    hint.label.set_visible(false);
                }
            },
        ));
    }
}

impl Drop for PresetHint {
    fn drop(&mut self) {
        if let Some(source) = self.pending.get_mut().take() { source.remove(); }
    }
}

struct PresetShortcuts {
    row: gtk::Box,
    buttons: Vec<gtk::Button>,
    more: gtk::Button,
    entries: RefCell<Vec<Option<String>>>,
    width: Cell<i32>,
    hint: Rc<PresetHint>,
    labels: Rc<RefCell<Vec<String>>>,
    accessible_labels: RefCell<Vec<String>>,
}

impl PresetShortcuts {
    fn new(hint: Rc<PresetHint>) -> Self {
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
        more.update_property(&[gtk::accessible::Property::Label(&label)]);
        row.append(&more);
        let labels = Rc::new(RefCell::new(vec![String::new(); buttons.len() + 1]));
        for (index, button) in buttons.iter().chain(std::iter::once(&more)).enumerate() {
            let motion = gtk::EventControllerMotion::new();
            let weak = Rc::downgrade(&hint);
            let labels = labels.clone();
            motion.connect_enter(move |_, _, _| {
                if let Some(hint) = weak.upgrade() {
                    let text = labels.borrow()[index].clone();
                    if !text.is_empty() { hint.enter(text); }
                }
            });
            let weak = Rc::downgrade(&hint);
            motion.connect_leave(move |_| {
                if let Some(hint) = weak.upgrade() { hint.leave(); }
            });
            button.add_controller(motion);
        }
        let accessible_labels = RefCell::new(vec![String::new(); buttons.len() + 1]);
        Self { row, buttons, more, entries: RefCell::new(Vec::new()), width: Cell::new(0), hint, labels, accessible_labels }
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

pub fn configure(button: &gtk::MenuButton, shell: &Rc<Shell>) -> Rc<dyn Fn()> {
    let weak = Rc::downgrade(shell);
    let manager = Rc::new(RefCell::new(None::<Rc<dyn Fn()>>));
    let callback = manager.clone();
    button.set_create_popup_func(move |button| {
        if let Some(shell) = weak.upgrade() {
            let (popover, manage) = popover(&shell, None);
            *callback.borrow_mut() = Some(manage);
            button.set_popover(Some(&popover));
        }
    });
    let weak_button = button.downgrade();
    Rc::new(move || {
        let Some(button) = weak_button.upgrade() else { return };
        button.popup();
        if let Some(manage) = manager.borrow().as_ref() { manage(); }
    })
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

fn popover(
    shell: &Rc<Shell>,
    dock: Option<(&Rc<QuickEditor>, &gtk::Box)>,
) -> (gtk::Popover, Rc<dyn Fn()>) {
    let popover = gtk::Popover::builder()
        .autohide(true)
        .position(gtk::PositionType::Top)
        .css_classes(["freequency-quick-eq-popover"])
        .build();
    let stack = gtk::Stack::builder()
        .hhomogeneous(false)
        .vhomogeneous(false)
        .build();
    let quick = dock.is_none().then(|| scroller(360));
    let advanced = scroller(420);
    // Construct the advanced surface only on request, and let its original map/unmap
    // lifecycle manage measurements, previews, persistence and device-specific profiles.
    let weak_shell = Rc::downgrade(shell);
    let weak_stack = stack.downgrade();
    let weak_advanced = advanced.downgrade();
    let surface = Rc::new(RefCell::new(None::<EqualizerSurface>));
    let open_advanced = Rc::new(move |manage: bool| {
        let (Some(shell), Some(stack), Some(advanced)) = (
            weak_shell.upgrade(), weak_stack.upgrade(), weak_advanced.upgrade(),
        ) else { return };
        if surface.borrow().is_none() {
            let editor = EqualizerSurface::new(&shell);
            advanced.set_child(Some(&editor.root));
            *surface.borrow_mut() = Some(editor);
        }
        stack.set_visible_child_name("advanced");
        if manage {
            if let Some(editor) = surface.borrow().clone() {
                glib::idle_add_local_once(move || {
                    if editor.root.is_mapped() { editor.present_presets(); }
                });
            }
        }
    });
    // Legacy quick EQ keeps its original page. The dock already has that
    // projection: its gear opens settings, never a second quick editor.
    let quick_header = if let Some(quick) = quick.as_ref() {
        let advanced_button = gtk::Button::with_label(&tr("Advanced"));
        let show_advanced = open_advanced.clone();
        advanced_button.connect_clicked(move |_| show_advanced(false));
        let (quick_page, quick_header, _, _) = QuickEditor::build(
            shell, close_button(&popover), Some(quick), &advanced_button, None,
        );
        stack.add_named(&quick_page, Some("quick"));
        Some(quick_header)
    } else { None };
    let home = if dock.is_some() { "settings" } else { "quick" };
    let (shortcut_scroll, draft_scroll) = if let Some((editor, _)) = dock {
        let settings = gtk::Box::new(gtk::Orientation::Vertical, 6);
        settings.set_width_request(300);
        for (label, manage) in [("Advanced", false), ("Manage presets", true)] {
            let button = gtk::Button::with_label(&tr(label));
            button.add_css_class("flat");
            let open = open_advanced.clone();
            button.connect_clicked(move |_| open(manage));
            settings.append(&button);
        }
        let shortcuts = gtk::Button::with_label(&tr("Customize preset shortcuts"));
        shortcuts.add_css_class("flat");
        let weak_stack = stack.downgrade();
        shortcuts.connect_clicked(move |_| {
            if let Some(stack) = weak_stack.upgrade() { stack.set_visible_child_name("shortcuts"); }
        });
        settings.append(&shortcuts);
        let drafts = gtk::Button::with_label(&tr("Equalizer drafts"));
        drafts.add_css_class("flat");
        let weak_stack = stack.downgrade();
        drafts.connect_clicked(move |_| {
            if let Some(stack) = weak_stack.upgrade() { stack.set_visible_child_name("drafts"); }
        });
        settings.append(&drafts);
        stack.add_named(&settings, Some("settings"));
        let (draft_page, draft_scroll) = editor.draft_preferences_page(&stack);
        stack.add_named(&draft_page, Some("drafts"));
        let (page, scroll) = editor.shortcut_preferences_page(&stack);
        stack.add_named(&page, Some("shortcuts"));
        (Some(scroll), Some(draft_scroll))
    } else { (None, None) };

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
            stack.set_visible_child_name(home);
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
    stack.set_visible_child_name(home);
    popover.set_child(Some(&stack));

    // Keep both pages above the bar, inside the application's vertical space.
    let weak_header = header.downgrade();
    let weak_quick_header = quick_header.as_ref().map(|header| header.downgrade());
    let dock_detail = dock.map(|(_, detail)| detail.downgrade());
    let weak_stack = stack.downgrade();
    popover.connect_show(move |popover| {
        let Some(stack) = weak_stack.upgrade() else { return };
        let Some(button) = popover.parent() else { return };
        let Some(bounds) = button.root().and_then(|root| button.compute_bounds(&root)) else {
            return;
        };
        let height = gtk::Orientation::Vertical;
        let frame = (popover.measure(height, -1).1 - stack.measure(height, -1).1).max(0);
        // The gear is on the footer, but its menu belongs above the whole
        // expanded instrument. All stack pages keep the same central anchor.
        let mut top = bounds.y() as i32;
        if let Some(detail) = dock_detail.as_ref().and_then(|detail| detail.upgrade()) {
            if let Some(detail_bounds) = detail.compute_bounds(&button) {
                let proposed_top = bounds.y() + detail_bounds.y();
                if proposed_top >= 160.0 {
                    top = proposed_top.round() as i32;
                    let center = detail_bounds.x() + detail_bounds.width() / 2.0;
                    popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(
                        center.round() as i32, detail_bounds.y().round() as i32 - 6, 1, 1,
                    )));
                } else {
                    // If the panel reaches the top of a short screen, GTK can
                    // place the menu relative to the actual gear instead.
                    popover.set_pointing_to(None);
                }
            }
        }
        let room = (top - frame - 8).max(1);
        let quick_header_height = weak_quick_header.as_ref().and_then(|h| h.upgrade())
            .map_or(0, |h| h.measure(height, -1).1 + 16);
        if let Some(quick) = quick.as_ref() {
            quick.set_max_content_height((room - quick_header_height).max(1));
        }
        let header_height = weak_header.upgrade().map_or(0, |h| h.measure(height, -1).1 + 6);
        advanced.set_max_content_height((room - header_height).max(1));
        for scroll in [shortcut_scroll.as_ref(), draft_scroll.as_ref()].into_iter().flatten() {
            scroll.set_max_content_height((room - 76).max(1));
        }
    });
    // Keep the selected page across dismissals, like Playback Settings. In particular,
    // an advanced preset dialog may hide and reopen this popover.
    (popover, Rc::new(move || open_advanced(true)))
}

/// A compact view of the same editor: the dock constructs it only on first
/// expansion. Selection stays in More; settings and management use the gear.
pub(super) fn dock_editor(
    shell: &Rc<Shell>,
    expand: gtk::Button,
) -> (gtk::Box, Rc<dyn Fn()>, gtk::Box) {
    let more = gtk::MenuButton::builder()
        .icon_name("rufin-applications-system-symbolic")
        .tooltip_text(tr("Settings"))
        .css_classes(["flat", "circular"])
        .build();
    more.update_property(&[gtk::accessible::Property::Label(&tr("Settings"))]);
    let (root, _, refresh, detail) = QuickEditor::build(shell, expand, None, &more, Some(&more));
    (root, refresh, detail)
}

struct Fader {
    scale: gtk::Scale,
    frequency: gtk::Label,
    value: gtk::Label,
}

// A private, in-process drag payload; IDs from media or other Lists are
// not accepted. The original list must still exist at drop time.
struct PresetShortcutDrag {
    id: String,
    list: glib::WeakRef<gtk::ListBox>,
}

fn reorder_preset_shortcut(order: &[String], moved: &str, target: &str, after: bool) -> Option<Vec<String>> {
    if moved == target { return None; }
    let mut next = order.to_vec();
    let from = next.iter().position(|id| id == moved)?;
    let value = next.remove(from);
    let to = next.iter().position(|id| id == target)? + usize::from(after);
    next.insert(to, value);
    (next != order).then_some(next)
}

struct QuickEditor {
    owner: Arc<PlaybackOwner>,
    shell: std::rc::Weak<Shell>,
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
    save_preset: gtk::Button,
    undo: gtk::Button,
    redo: gtk::Button,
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
        dock_gear: Option<&gtk::MenuButton>,
    ) -> (gtk::Box, gtk::Box, Rc<dyn Fn()>, gtk::Box) {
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
        header.append(&close);
        let preset_hint = compact.then(PresetHint::new);
        if let Some(hint) = preset_hint.as_ref() {
            let header_overlay = gtk::Overlay::new();
            header_overlay.set_child(Some(&header));
            header_overlay.add_overlay(&hint.label);
            header_overlay.set_measure_overlay(&hint.label, false);
            root.append(&header_overlay);
        } else {
            root.append(&header);
        }
        // The detail surface is not a second editor. All controls below and
        // the compact shortcuts share this QuickEditor and its subscription.
        let content = gtk::Box::new(gtk::Orientation::Vertical, if compact { 4 } else { 8 });
        if let Some(scroller) = scroller {
            scroller.set_child(Some(&content));
            root.append(scroller);
        } else {
            content.set_vexpand(true);
            content.add_css_class("freequency-quick-eq");
            content.add_css_class("freequency-dock-eq-detail");
            let detail_title = gtk::Label::new(Some(&tr("Equalizer")));
            detail_title.add_css_class("heading");
            content.append(&detail_title);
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
        let shortcuts = preset_hint.map(PresetShortcuts::new);
        let shortcut_host = shortcuts.as_ref().map(|shortcuts| {
            let host = crate::widgets::layout::width_allocation_owner(&shortcuts.row, |_| {});
            root.append(&host);
            host
        });

        let fader_row = gtk::Box::new(gtk::Orientation::Horizontal, 1);
        fader_row.set_homogeneous(true);
        fader_row.set_vexpand(true);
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
            scale.set_size_request(-1, if compact { 48 } else { 105 });
            scale.set_vexpand(true);
            scale.set_hexpand(true);
            scale.add_css_class("quick-eq-scale");
            // The real engine's graphic range is -24..+12 dB, not a symmetric
            // range. GTK positions this reference at the actual 0 dB gain.
            scale.add_mark(0.0, gtk::PositionType::Left, (index == 0 && !compact).then_some("0"));
            let frequency = gtk::Label::new(None);
            frequency.add_css_class("quick-eq-frequency");
            value.set_visible(true);
            column.set_vexpand(true);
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
        gain.set_visible(true);
        content.append(&gain);
        let error = gtk::Label::new(None);
        error.set_wrap(true);
        error.set_xalign(0.0);
        error.add_css_class("error");
        content.append(&error);

        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let reset = if compact { gtk::Button::from_icon_name("rufin-list-remove-symbolic") }
            else { gtk::Button::with_label(&tr("Reset bands")) };
        reset.set_tooltip_text(Some(&tr("Reset bands")));
        reset.update_property(&[gtk::accessible::Property::Label(&tr("Reset bands"))]);
        reset.set_halign(gtk::Align::Start);
        footer.append(&reset);
        let restore_preset = gtk::Button::from_icon_name("rufin-view-refresh-symbolic");
        let restore_label = tr("Restore original preset");
        restore_preset.set_tooltip_text(Some(&restore_label));
        restore_preset.update_property(&[gtk::accessible::Property::Label(&restore_label)]);
        restore_preset.set_visible(false);
        footer.append(&restore_preset);
        let action_button = |icon: &str, label: &str| {
            let button = gtk::Button::from_icon_name(icon);
            let text = tr(label);
            button.add_css_class("flat");
            button.set_tooltip_text(Some(&text));
            button.update_property(&[gtk::accessible::Property::Label(&text)]);
            button.set_visible(compact);
            footer.append(&button);
            button
        };
        let save_preset = action_button("rufin-document-save-symbolic", "Save preset");

        let undo = action_button("rufin-edit-undo-symbolic", "Undo");
        let redo = action_button("rufin-edit-redo-symbolic", "Redo");
        advanced.set_hexpand(true);
        advanced.set_halign(gtk::Align::End);
        footer.append(advanced);
        content.append(&footer);

        let owner = shell.products.playback.clone();
        let view = owner.equalizer_view(String::new());
        let editor = Rc::new(Self {
            owner,
            shell: Rc::downgrade(shell),
            dock: compact,
            runtime: shell.products.runtime.clone(),
            feedback: shell.player_ui.control_feedback.clone(),
            view: RefCell::new(view.clone()),
            syncing: Cell::new(false),
            preset_busy: Cell::new(false),
            enabled, presets, names, items: RefCell::new(Vec::new()), preset_modified,
            shortcuts, restore_preset, save_preset, undo, redo,
            fader_row, faders, reset, gain, status, error,
            listener: RefCell::new(None),
            pending: RefCell::new(None),
        });
        editor.connect();
        if let Some(gear) = dock_gear {
            let weak = Rc::downgrade(&editor);
            let detail = content.downgrade();
            gear.set_create_popup_func(move |gear| {
                let (Some(editor), Some(detail)) = (weak.upgrade(), detail.upgrade()) else { return };
                let Some(shell) = editor.shell.upgrade() else { return };
                let (settings, _) = popover(&shell, Some((&editor, &detail)));
                gear.set_popover(Some(&settings));
            });
        }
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
        // The root owns the UI projection; every signal callback refers to it weakly.
        let _ = root.add_weak_ref_notify_local(move || drop(editor));
        (root, header, refresh, content)
    }

    fn suspend(&self) {
        if let Some(shortcuts) = self.shortcuts.as_ref() { shortcuts.hint.clear(); }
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
        let weak = Rc::downgrade(self);
        self.save_preset.connect_clicked(move |button| {
            if let Some(editor) = weak.upgrade() { editor.request_save_preset(button); }
        });
        for (button, redo) in [(&self.undo, false), (&self.redo, true)] {
            let weak = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                let Some(editor) = weak.upgrade() else { return };
                let Some(output) = editor.edit_output(false) else { return };
                editor.commit_pending();
                let owner = editor.owner.clone();
                editor.run_preset_operation(async move { owner.step_equalizer_history(output, redo).await });
            });
        }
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

    fn request_save_preset(self: &Rc<Self>, anchor: &gtk::Button) {
        let Some(output) = self.edit_output(false) else { return };
        self.commit_pending();
        let view = self.view.borrow().clone();
        if view.save_target.is_some() {
            let owner = self.owner.clone();
            self.run_preset_operation(async move { owner.save_equalizer_preset(output, None).await.map(|_| ()) });
        } else {
            let weak = Rc::downgrade(self);
            crate::player::preset_name::present(anchor, crate::player::preset_name::NameAction::Save,
                &view.name, move |name| {
                    let Some(editor) = weak.upgrade() else { return };
                    if editor.edit_output(false).as_deref() != Some(output.as_str()) {
                        editor.feedback.show_feedback_toast(tr("Equalizer output changed"));
                        return;
                    }
                    // Reject a stale naming dialog if another editor changed the draft.
                    let current = editor.owner.equalizer_view(String::new());
                    if current.profile != view.profile || current.save_target != view.save_target
                        || current.preset_id != view.preset_id {
                        editor.refresh(current);
                        editor.feedback.show_feedback_toast(tr("Equalizer changed; reopen Save preset"));
                        return;
                    }
                    let owner = editor.owner.clone();
                    let output = output.clone();
                    editor.run_preset_operation(async move { owner.save_equalizer_preset(output, Some(name)).await.map(|_| ()) });
                });
        }
    }

    fn run_preset_operation<E: std::fmt::Display + Send + 'static>(
        self: &Rc<Self>, future: impl Future<Output = Result<(), E>> + Send + 'static,
    ) {
        self.preset_busy.set(true);
        self.refresh(self.owner.equalizer_view(String::new()));
        let task = self.runtime.spawn(future);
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

    fn select_preset(self: &Rc<Self>, output: String, preset: Option<String>) {
        self.commit_pending();
        let owner = self.owner.clone();
        // Selection does not change Enabled. The core keeps the draft separately
        // from a saved selection, including while the processing is bypassed.
        self.run_preset_operation(async move { owner.select_equalizer_preset(output, preset).await });
    }

    fn open_presets(self: &Rc<Self>, target: &gtk::Widget) {
        let Some(output) = self.edit_output(false) else { return };
        let view = self.view.borrow();
        let selected = shortcut_selection(&view);
        let visible: Vec<Option<String>> = self.shortcuts.as_ref().map_or_else(Vec::new, |shortcuts| {
            shortcuts.entries.borrow().iter().zip(&shortcuts.buttons)
                .filter(|(_, button)| button.is_visible())
                .map(|(id, _)| id.clone()).collect()
        });
        let menu = crate::widgets::interactions::ContextMenuSurface::new(target, "eq-presets", None);
        let items = self.items.borrow();
        for (id, label) in items.iter().map(|item| (Some(item.id.clone()), preset_label(item)))
            .chain(std::iter::once((None, tr("Custom"))))
            .filter(|(id, _)| !visible.contains(id))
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
        menu.popover().add_css_class("freequency-preset-overflow");
        menu.popover().set_position(gtk::PositionType::Top);
        menu.popup();
    }

    fn shortcut_order(&self) -> Vec<String> {
        let configured = self.shell.upgrade().and_then(|shell| {
            shell.settings.current.borrow().layout.dock_eq_shortcuts.clone()
        });
        ordered_shortcuts(configured.as_deref(), &self.items.borrow())
    }

    fn save_shortcut_order(&self, order: Option<Vec<String>>) {
        let Some(shell) = self.shell.upgrade() else { return };
        shell.settings.update_app_settings("dock preset shortcuts", |settings| {
            let changed = settings.layout.dock_eq_shortcuts != order;
            settings.layout.dock_eq_shortcuts = order;
            changed
        });
        self.refresh_shortcuts(&self.view.borrow());
    }

    // The submenu replaces the gear menu in its stack, rather than opening
    // a separately positioned dialog. Reuse the desktop editor and settings.
    fn draft_preferences_page(self: &Rc<Self>, stack: &gtk::Stack) -> (gtk::Box, gtk::ScrolledWindow) {
        let page = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let back = gtk::Button::from_icon_name("rufin-go-previous-symbolic");
        back.add_css_class("flat");
        back.set_tooltip_text(Some(&tr("Back")));
        back.update_property(&[gtk::accessible::Property::Label(&tr("Back"))]);
        let weak_stack = stack.downgrade();
        back.connect_clicked(move |_| {
            if let Some(stack) = weak_stack.upgrade() { stack.set_visible_child_name("settings"); }
        });
        header.append(&back);
        let title = gtk::Label::new(Some(&tr("Equalizer drafts")));
        title.add_css_class("heading");
        title.set_hexpand(true);
        header.append(&title);
        page.append(&header);
        let list = gtk::ListBox::new();
        list.add_css_class("boxed-list");
        list.set_selection_mode(gtk::SelectionMode::None);
        let scroll = scroller(300);
        scroll.set_child(Some(&list));
        page.append(&scroll);
        let weak = Rc::downgrade(self);
        let weak_stack = stack.downgrade();
        list.connect_map(move |list| {
            let (Some(editor), Some(stack)) = (weak.upgrade(), weak_stack.upgrade()) else { return };
            while let Some(child) = list.first_child() { list.remove(&child); }
            let Some(output) = editor.edit_output(false) else { return };
            let drafts = editor.owner.equalizer_drafts(output.clone());
            if drafts.is_empty() {
                list.append(&gtk::Label::new(Some(&tr("No saved drafts"))));
                return;
            }
            for (index, item) in drafts.into_iter().enumerate().rev() {
                let name = format!("{} · {}", index + 1, preset_label(&item));
                let row = adw::ActionRow::builder().title(&name).use_markup(false).build();
                let restore = gtk::Button::with_label(&tr("Restore"));
                restore.add_css_class("flat");
                let weak = Rc::downgrade(&editor);
                let captured_output = output.clone();
                let id = item.id.clone();
                let weak_stack = stack.downgrade();
                restore.connect_clicked(move |_| {
                    let Some(editor) = weak.upgrade() else { return };
                    if editor.edit_output(false).as_deref() != Some(captured_output.as_str()) { return; }
                    editor.commit_pending();
                    let owner = editor.owner.clone();
                    let output = captured_output.clone();
                    let id = id.clone();
                    if let Some(stack) = weak_stack.upgrade() { stack.set_visible_child_name("settings"); }
                    editor.run_preset_operation(async move { owner.manage_equalizer_draft(output, id, true).await });
                });
                row.add_suffix(&restore);
                let discard = gtk::Button::with_label(&tr("Discard"));
                discard.add_css_class("flat");
                let weak = Rc::downgrade(&editor);
                let captured_output = output.clone();
                let id = item.id;
                let weak_stack = stack.downgrade();
                discard.connect_clicked(move |button| {
                    let Some(editor) = weak.upgrade() else { return };
                    if editor.edit_output(false).as_deref() != Some(captured_output.as_str()) { return; }
                    let dialog = adw::AlertDialog::builder().heading(tr("Discard draft?"))
                        .body(tr("Remove only this archived equalizer draft.")).build();
                    dialog.add_response("cancel", &tr("Cancel"));
                    dialog.add_response("discard", &tr("Discard"));
                    dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
                    dialog.set_default_response(Some("cancel"));
                    dialog.set_close_response("cancel");
                    crate::widgets::popup::hide_popover_while_open(&dialog, button);
                    let weak = Rc::downgrade(&editor);
                    let output = captured_output.clone();
                    let id = id.clone();
                    let weak_stack = weak_stack.clone();
                    dialog.choose(Some(button), None::<&gtk::gio::Cancellable>, move |response| {
                        let Some(editor) = weak.upgrade() else { return };
                        if response != "discard" || editor.edit_output(false).as_deref() != Some(output.as_str()) { return; }
                        editor.commit_pending();
                        let owner = editor.owner.clone();
                        if let Some(stack) = weak_stack.upgrade() { stack.set_visible_child_name("settings"); }
                        editor.run_preset_operation(async move { owner.manage_equalizer_draft(output, id, false).await });
                    });
                });
                row.add_suffix(&discard);
                list.append(&row);
            }
        });
        (page, scroll)
    }

    fn shortcut_preferences_page(self: &Rc<Self>, stack: &gtk::Stack) -> (gtk::Box, gtk::ScrolledWindow) {
        let page = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let back = gtk::Button::from_icon_name("rufin-go-previous-symbolic");
        back.add_css_class("flat");
        back.set_tooltip_text(Some(&tr("Back")));
        back.update_property(&[gtk::accessible::Property::Label(&tr("Back"))]);
        let weak_stack = stack.downgrade();
        back.connect_clicked(move |_| {
            if let Some(stack) = weak_stack.upgrade() { stack.set_visible_child_name("settings"); }
        });
        header.append(&back);
        let title = gtk::Label::new(Some(&tr("Preset shortcuts")));
        title.add_css_class("heading");
        title.set_hexpand(true);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        header.append(&title);
        let reset = gtk::Button::from_icon_name("rufin-view-refresh-symbolic");
        reset.add_css_class("flat");
        reset.set_tooltip_text(Some(&tr("Reset to defaults")));
        reset.update_property(&[gtk::accessible::Property::Label(&tr("Reset to defaults"))]);
        header.append(&reset);
        page.append(&header);

        let list = gtk::ListBox::new();
        list.add_css_class("boxed-list");
        list.set_selection_mode(gtk::SelectionMode::None);
        let scroll = scroller(360);
        scroll.set_child(Some(&list));
        page.append(&scroll);
        let weak = Rc::downgrade(self);
        let weak_list = list.downgrade();
        reset.connect_clicked(move |_| {
            let (Some(editor), Some(list)) = (weak.upgrade(), weak_list.upgrade()) else { return };
            editor.save_shortcut_order(None);
            editor.populate_shortcut_preferences(&list);
        });
        let weak = Rc::downgrade(self);
        list.connect_map(move |list| {
            if let Some(editor) = weak.upgrade() { editor.populate_shortcut_preferences(list); }
        });
        (page, scroll)
    }

    fn populate_shortcut_preferences(self: &Rc<Self>, list: &gtk::ListBox) {
        while let Some(child) = list.first_child() { list.remove(&child); }
        let order = self.shortcut_order();
        let items = self.items.borrow();
        let mut ids = order.clone();
        for id in items.iter().map(|item| item.id.as_str()).chain(std::iter::once("")) {
            if !ids.iter().any(|prior| prior == id) { ids.push(id.to_owned()); }
        }
        for id in ids {
            let position = order.iter().position(|prior| prior == &id);
            let name = items.iter().find(|item| item.id == id)
                .map_or_else(|| tr("Custom"), preset_label);
            let row = adw::ActionRow::builder().title(&name).use_markup(false).build();
            let icon = gtk::Image::from_icon_name(preset_icon(&id));
            row.add_prefix(&icon);
            if position.is_some() {
                let handle = gtk::Image::from_icon_name("rufin-list-drag-handle-symbolic");
                handle.add_css_class("dim-label");
                handle.set_tooltip_text(Some(&tr("Drag to reorder")));
                // Keep the normal cursor visible; only the handle starts drag.
                handle.set_cursor_from_name(Some("default"));
                row.add_prefix(&handle);
                let source = gtk::DragSource::builder().actions(gtk::gdk::DragAction::MOVE).build();
                let preview = crate::widgets::media_drag::MediaDragPreviewBinding::default();
                preview.connect(&source);
                let weak_list = list.downgrade();
                let moved = id.clone();
                let drag_name = name.clone();
                source.connect_prepare(move |_, _, _| {
                    preview.clear();
                    let list = weak_list.upgrade()?;
                    preview.prepare(drag_name.clone(), None);
                    let payload = glib::BoxedAnyObject::new(PresetShortcutDrag {
                        id: moved.clone(), list: list.downgrade(),
                    });
                    Some(gtk::gdk::ContentProvider::for_value(&payload.to_value()))
                });
                handle.add_controller(source);

                let drop = gtk::DropTarget::new(glib::BoxedAnyObject::static_type(), gtk::gdk::DragAction::MOVE);
                let weak = Rc::downgrade(self);
                let weak_list = list.downgrade();
                let target_id = id.clone();
                drop.connect_drop(move |drop, value, _, y| {
                    let (Some(editor), Some(list), Ok(payload)) =
                        (weak.upgrade(), weak_list.upgrade(), value.get::<glib::BoxedAnyObject>())
                    else { return false };
                    let Ok(payload) = payload.try_borrow::<PresetShortcutDrag>() else { return false };
                    if payload.list.upgrade().as_ref() != Some(&list) { return false; }
                    let after = drop.widget().is_some_and(|widget| y >= f64::from(widget.height()) / 2.0);
                    let Some(order) = reorder_preset_shortcut(&editor.shortcut_order(), &payload.id, &target_id, after)
                    else { return false };
                    editor.save_shortcut_order(Some(order));
                    // Rebuild after the drop callback returns, not while GTK
                    // still owns the source/target widgets for the native drag.
                    let weak = Rc::downgrade(&editor);
                    let weak_list = list.downgrade();
                    glib::idle_add_local_once(move || {
                        if let (Some(editor), Some(list)) = (weak.upgrade(), weak_list.upgrade()) {
                            editor.populate_shortcut_preferences(&list);
                        }
                    });
                    true
                });
                crate::widgets::media_drag::style_order_drop_target(&drop, true, |_| true);
                row.add_controller(drop);
            }
            // Only pinned rows have movement controls; all can be added/removed
            // without selecting the associated DSP preset.
            let actions = [
                ("Move up", "rufin-go-up-symbolic", position.is_some_and(|i| i > 0), -1),
                ("Move down", "rufin-go-down-symbolic", position.is_some_and(|i| i + 1 < order.len()), 1),
                (if position.is_some() { "Remove" } else { "Add" },
                 if position.is_some() { "rufin-list-remove-symbolic" } else { "rufin-list-add-symbolic" },
                 position.is_some() || order.len() < MAX_PINNED_PRESETS, 0),
            ];
            for (title, icon, enabled, delta) in actions {
                if position.is_none() && delta != 0 { continue; }
                let button = gtk::Button::from_icon_name(icon);
                button.add_css_class("flat");
                button.set_valign(gtk::Align::Center);
                let hint = format!("{}: {name}", tr(title));
                button.set_tooltip_text(Some(&hint));
                button.update_property(&[gtk::accessible::Property::Label(&hint)]);
                button.set_sensitive(enabled);
                row.add_suffix(&button);
                let weak = Rc::downgrade(self);
                let weak_list = list.downgrade();
                let id = id.clone();
                button.connect_clicked(move |_| {
                    let (Some(editor), Some(list)) = (weak.upgrade(), weak_list.upgrade()) else { return };
                    let mut order = editor.shortcut_order();
                    let index = order.iter().position(|prior| prior == &id);
                    if delta == 0 {
                        if let Some(index) = index { order.remove(index); }
                        else if order.len() < MAX_PINNED_PRESETS { order.push(id.clone()); }
                    } else if let Some(index) = index {
                        let next = index as i32 + delta;
                        if next >= 0 && (next as usize) < order.len() { order.swap(index, next as usize); }
                    }
                    editor.save_shortcut_order(Some(order));
                    editor.populate_shortcut_preferences(&list);
                });
            }
            list.append(&row);
        }
    }

    fn refresh_shortcuts(&self, view: &EqView) {
        let Some(shortcuts) = self.shortcuts.as_ref() else { return };
        let items = self.items.borrow();
        let selected = shortcut_selection(view);
        let editable = !view.cast && view.unavailable.is_none() && !self.preset_busy.get();
        let mut entries: Vec<Option<String>> = self.shortcut_order().into_iter()
            .map(|id| (!id.is_empty()).then_some(id)).collect();
        let pinned_count = entries.len();
        // A selected custom-named or non-default built-in preset is a first-class
        // temporary shortcut. Never change the underlying saved order.
        if !entries.iter().any(|entry| entry.as_deref() == selected)
            && selected.is_none_or(|id| items.iter().any(|item| item.id == id))
        {
            entries.push(selected.map(str::to_owned));
        }
        if *shortcuts.entries.borrow() != entries { shortcuts.hint.clear(); }
        let selected_index = entries.iter().position(|entry| entry.as_deref() == selected);
        let shown = shortcut_indices(entries.len(), selected_index, shortcuts.width.get());
        // Even when there is more width, an overflow selection replaces the
        // last visible slot rather than adding to the configured shortcut count.
        let maximum = pinned_count.max(1);
        let shown = if shown.len() > maximum {
            shortcut_indices(entries.len(), selected_index,
                (maximum as i32 + 1) * (PRESET_BUTTON_WIDTH + PRESET_BUTTON_GAP) - PRESET_BUTTON_GAP)
        } else { shown };
        for (index, button) in shortcuts.buttons.iter().enumerate() {
            let Some(id) = entries.get(index) else {
                if button.is_visible() { shortcuts.hint.clear(); }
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
            if shortcuts.labels.borrow()[index] != name {
                shortcuts.labels.borrow_mut()[index] = name;
            }
            if shortcuts.accessible_labels.borrow()[index] != hint {
                button.update_property(&[gtk::accessible::Property::Label(&hint)]);
                shortcuts.accessible_labels.borrow_mut()[index] = hint;
            }
            for (class, active) in [("preset-selected", chosen && view.enabled),
                ("preset-bypassed", chosen && !view.enabled)] {
                if active { button.add_css_class(class); } else { button.remove_css_class(class); }
            }
            button.set_sensitive(editable);
            let visible = shown.contains(&index);
            if !visible && button.is_visible() { shortcuts.hint.clear(); }
            button.set_visible(visible);
        }
        shortcuts.more.set_sensitive(editable);
        let has_overflow = shown.len() < items.len() + 1;
        if !has_overflow && shortcuts.more.is_visible() { shortcuts.hint.clear(); }
        shortcuts.more.set_visible(has_overflow);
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
        let index = shortcuts.buttons.len();
        if shortcuts.accessible_labels.borrow()[index] != more_label {
            shortcuts.more.update_property(&[gtk::accessible::Property::Label(&more_label)]);
            shortcuts.accessible_labels.borrow_mut()[index] = more_label.clone();
            shortcuts.labels.borrow_mut()[index] = more_label;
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
        let can_restore = view.preset_id.is_some() && view.modified;
        self.restore_preset.set_visible(self.dock || can_restore);
        self.restore_preset.set_sensitive(editable && can_restore);
        self.save_preset.set_sensitive(editable && (view.modified || view.preset_id.is_none()));
        let (undo, redo) = self.owner.equalizer_history_status(view.output.clone());
        self.undo.set_sensitive(editable && undo);
        self.redo.set_sensitive(editable && redo);
        self.refresh_shortcuts(&view);
        self.fader_row.set_visible(classic);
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
        if self.dock {
            let title = if available && classic { tr("Equalizer") } else { status.clone() };
            self.enabled.set_tooltip_text(Some(&title));
            self.enabled.update_property(&[gtk::accessible::Property::Description(&title)]);
        }
        self.status.set_visible(true);
        self.gain.set_visible(available);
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
    fn freequency_dock_preset_shortcut_drag_reorders_only_pinned_ids() {
        let order = ["flat", "rock", "", "pop"].map(str::to_owned);
        assert_eq!(reorder_preset_shortcut(&order, "pop", "rock", false).unwrap(), ["flat", "pop", "rock", ""]);
        assert_eq!(reorder_preset_shortcut(&order, "flat", "", true).unwrap(), ["rock", "", "flat", "pop"]);
        assert_eq!(reorder_preset_shortcut(&order, "", "flat", false).unwrap(), ["", "flat", "rock", "pop"]);
        assert!(reorder_preset_shortcut(&order, "flat", "rock", false).is_none());
        assert!(reorder_preset_shortcut(&order, "rock", "rock", true).is_none());
        assert!(reorder_preset_shortcut(&order, "vocal", "rock", true).is_none());
        assert!(reorder_preset_shortcut(&order, "rock", "vocal", false).is_none());
        assert_eq!(order, ["flat", "rock", "", "pop"]);
    }

    #[test]
    fn freequency_dock_preset_shortcut_order_preserves_explicit_choices() {
        let items = ["flat", "rock", "pop", "saved-1"].map(|id| EqPresetSummary {
            id: id.into(), name: id.into(), builtin: true,
        });
        assert_eq!(ordered_shortcuts(None, &items), ["flat", "rock", "pop", ""]);
        assert!(ordered_shortcuts(Some(&[]), &items).is_empty());
        let configured = ["saved-1", "missing", "rock", "rock", "", "flat"].map(str::to_owned);
        assert_eq!(ordered_shortcuts(Some(&configured), &items), ["saved-1", "rock", "", "flat"]);
        // Ordering remains untouched by width/selected projection.
        assert_eq!(shortcut_indices(4, Some(3), 102), [0, 3]);
        assert_eq!(configured[0], "saved-1");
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
