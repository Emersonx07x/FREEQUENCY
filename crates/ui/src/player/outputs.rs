use crate::shell::shell::Shell;
use crate::widgets::controls::set_active;
use crate::widgets::settings::follow_while_mapped;
use adw::prelude::*;
use localization::tr;
use playback::{AudioOutput, PlaybackOutput, PlaybackSettings};
use rufin_core::settings::{BitPerfectChoice, bit_perfect_choice, presentation};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

type AudioOutputOptions = Vec<(Option<String>, String)>;
const AUDIO_OUTPUT_REFRESH_INTERVAL: Duration = Duration::from_secs(2);

// Browser/renderer streams run on this engine too, but do not use its physical output.
fn is_physical_output(output: &PlaybackOutput) -> bool {
    matches!(output, PlaybackOutput::Local)
}

pub fn warm_audio_output_cache(shell: &Rc<Shell>) {
    request_audio_output_refresh(shell);
}

pub fn select_previous_audio_output(shell: &Rc<Shell>) {
    cycle_audio_output(shell, -1);
}

pub fn select_next_audio_output(shell: &Rc<Shell>) {
    cycle_audio_output(shell, 1);
}

fn cycle_audio_output(shell: &Rc<Shell>, direction: isize) {
    if !is_physical_output(&shell.products.playback.playback_output()) {
        return;
    }
    let selected = shell
        .settings
        .current
        .borrow()
        .playback
        .audio_output
        .clone();
    let (next_id, next_title) = {
        let outputs = playback_output_options(&shell.player_ui.controls.audio_outputs.borrow());
        let current = audio_output_index(&outputs, selected.as_deref()).unwrap_or_default();
        let Some(next) = adjacent_audio_output_index(outputs.len(), current, direction) else {
            return;
        };
        outputs[next].clone()
    };
    shell
        .player_ui
        .update_playback_settings(|settings| settings.audio_output = next_id.clone());
    if shell.settings.current.borrow().playback.audio_output == next_id {
        shell
            .control_feedback
            .show_control_feedback_toast(next_title);
    }
}

pub fn audio_output_dropdown(shell: &Rc<Shell>, width: i32) -> gtk::DropDown {
    let selected = shell
        .settings
        .current
        .borrow()
        .playback
        .audio_output
        .clone();
    let selected = Rc::new(RefCell::new(selected));
    let options = Rc::new(RefCell::new(Vec::new()));
    let syncing = Rc::new(Cell::new(false));
    let dropdown = gtk::DropDown::from_strings(&[]);
    dropdown.add_css_class("audio-output-dropdown");
    dropdown.set_valign(gtk::Align::Center);
    dropdown.set_width_request(width);
    configure_output_dropdown_factory(&dropdown);
    refresh_audio_output_dropdown(&dropdown, shell, &options, &selected, &syncing);

    let output_shell = Rc::downgrade(shell);
    let output_options = Rc::clone(&options);
    let output_selected = Rc::clone(&selected);
    let output_syncing = Rc::clone(&syncing);
    dropdown.connect_selected_notify(move |dropdown| {
        if output_syncing.get() {
            return;
        }
        let Some(output_shell) = output_shell.upgrade() else {
            return;
        };
        let Some((id, title)) = output_options
            .borrow()
            .get(dropdown.selected() as usize)
            .cloned()
        else {
            return;
        };
        *output_selected.borrow_mut() = id.clone();
        dropdown.set_tooltip_text(Some(&title));
        output_shell
            .player_ui
            .update_playback_settings(|settings| settings.audio_output = id);
    });

    request_audio_output_refresh(shell);
    watch_audio_output_dropdown_refresh(shell, &dropdown, options, selected, syncing);
    dropdown
}

pub fn casting_network_dropdown(shell: &Rc<Shell>, width: i32) -> gtk::DropDown {
    let selected = shell
        .settings
        .current
        .borrow()
        .cast_network_interface
        .clone();
    let mut options = vec![(None, tr("Automatic"))];
    options.extend(
        shell
            .products
            .playback
            .available_cast_networks()
            .into_iter()
            .map(|network| {
                (
                    Some(network.id),
                    format!("{} ({})", network.name, network.address),
                )
            }),
    );
    let selected_index = audio_output_index(&options, selected.as_deref()).unwrap_or_default();
    let titles = options
        .iter()
        .map(|(_, title)| title.as_str())
        .collect::<Vec<_>>();
    let dropdown = gtk::DropDown::from_strings(&titles);
    dropdown.set_selected(selected_index as u32);
    dropdown.set_tooltip_text(options.get(selected_index).map(|(_, title)| title.as_str()));
    dropdown.set_valign(gtk::Align::Center);
    dropdown.set_width_request(width);
    configure_output_dropdown_factory(&dropdown);

    let network_shell = Rc::downgrade(shell);
    dropdown.connect_selected_notify(move |dropdown| {
        let Some((id, title)) = options.get(dropdown.selected() as usize) else {
            return;
        };
        dropdown.set_tooltip_text(Some(title));
        let Some(network_shell) = network_shell.upgrade() else {
            return;
        };
        network_shell
            .settings
            .set_app_setting("casting network setting", id.clone(), |settings| {
                &mut settings.cast_network_interface
            });
    });
    dropdown
}

fn configure_output_dropdown_factory(dropdown: &gtk::DropDown) {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let label = gtk::Label::new(None);
        label.set_xalign(0.0);
        label.set_halign(gtk::Align::Fill);
        label.set_hexpand(true);
        label.set_width_request(1);
        label.set_max_width_chars(24);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        item.set_child(Some(&label));
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let Some(label) = item
            .child()
            .and_then(|child| child.downcast::<gtk::Label>().ok())
        else {
            return;
        };
        let Some(value) = item
            .item()
            .and_then(|value| value.downcast::<gtk::StringObject>().ok())
        else {
            return;
        };
        label.set_text(&value.string());
    });
    dropdown.set_factory(Some(&factory));
}

fn refresh_audio_output_dropdown(
    dropdown: &gtk::DropDown,
    shell: &Rc<Shell>,
    options: &Rc<RefCell<AudioOutputOptions>>,
    selected: &Rc<RefCell<Option<String>>>,
    syncing: &Rc<Cell<bool>>,
) {
    let selected_id = selected.borrow().clone();
    let mut shown = playback_output_options(&shell.player_ui.controls.audio_outputs.borrow());
    // A selected device that is away stays the selection.
    let selected_index = audio_output_index(&shown, selected_id.as_deref()).unwrap_or_else(|| {
        shown.push((selected_id, tr("Unavailable output")));
        shown.len() - 1
    });
    let titles = shown
        .iter()
        .map(|(_, title)| title.as_str())
        .collect::<Vec<_>>();
    let model = gtk::StringList::new(&titles);

    syncing.set(true);
    dropdown.set_model(Some(&model));
    dropdown.set_selected(selected_index as u32);
    dropdown.set_tooltip_text(shown.get(selected_index).map(|(_, title)| title.as_str()));
    syncing.set(false);
    *options.borrow_mut() = shown;
}

fn request_audio_output_refresh(shell: &Rc<Shell>) {
    if *shell
        .player_ui
        .controls
        .audio_output_refresh_running
        .borrow()
    {
        return;
    }
    if shell
        .player_ui
        .controls
        .audio_output_refreshed_at
        .get()
        .is_some_and(|refreshed_at| refreshed_at.elapsed() < AUDIO_OUTPUT_REFRESH_INTERVAL)
    {
        return;
    }
    shell
        .player_ui
        .controls
        .audio_output_refresh_running
        .send_replace(true);

    let transport = shell.products.playback.clone();
    let refresh = shell
        .products
        .runtime
        .spawn_blocking(move || transport.available_audio_outputs());

    let shell = Rc::downgrade(shell);
    gtk::glib::spawn_future_local(async move {
        let result = refresh.await;
        let Some(shell) = shell.upgrade() else { return };
        if let Ok(outputs) = result {
            shell.player_ui.controls.audio_outputs.replace(outputs);
        }
        update_local_output_button(&shell);
        #[cfg(target_os = "windows")]
        shell.refresh_tray_audio_outputs();
        shell
            .player_ui
            .controls
            .audio_output_refreshed_at
            .set(Some(Instant::now()));
        shell
            .player_ui
            .controls
            .audio_output_refresh_running
            .send_replace(false);
    });
}

fn watch_audio_output_dropdown_refresh(
    shell: &Rc<Shell>,
    dropdown: &gtk::DropDown,
    options: Rc<RefCell<AudioOutputOptions>>,
    selected: Rc<RefCell<Option<String>>>,
    syncing: Rc<Cell<bool>>,
) {
    let mut refresh = shell
        .player_ui
        .controls
        .audio_output_refresh_running
        .subscribe();
    if !*refresh.borrow() {
        return;
    }
    let weak_dropdown = dropdown.downgrade();
    let shell = Rc::downgrade(shell);
    let task = gtk::glib::spawn_future_local(async move {
        if refresh.wait_for(|running| !running).await.is_err() {
            return;
        }
        if let (Some(dropdown), Some(shell)) = (weak_dropdown.upgrade(), shell.upgrade()) {
            refresh_audio_output_dropdown(&dropdown, &shell, &options, &selected, &syncing);
        }
    });
    let _ = dropdown.add_weak_ref_notify_local(move || task.abort());
}

/// Local audio hardware, unlike casting. Backend outputs expose an ID, name and holdability,
/// not the device class or a negotiated sample format. Only use recognizable name hints for
/// the icon; never invent sample rates, bit depths, or a physical device for System default.
fn local_output_icon(name: Option<&str>) -> &'static str {
    let Some(name) = name else { return "rufin-audio-headphones-symbolic" };
    let lower = name.to_lowercase();
    if ["hdmi", "displayport"].iter().any(|part| lower.contains(*part)) {
        "rufin-video-display-symbolic"
    } else if ["headphone", "headset", "fone", "earphone"].iter().any(|part| lower.contains(*part)) {
        "rufin-audio-headphones-symbolic"
    } else if ["speaker", "alto-falante", "lautsprecher"].iter().any(|part| lower.contains(*part)) {
        "rufin-speaker-front-symbolic"
    } else {
        "rufin-audio-x-generic-symbolic"
    }
}

pub(crate) fn local_output_options(discovered: &[AudioOutput], selected_id: Option<&str>) -> Vec<(Option<String>, String, bool)> {
    let mut choices = playback_output_options(discovered)
        .into_iter().map(|(id, title)| (id, title, true)).collect::<Vec<_>>();
    // A disconnected configured device stays selected and unavailable; never silently
    // mark the Windows default as selected or send a switch to a missing device.
    if let Some(selected) = selected_id
        && !choices.iter().any(|(id, _, _)| id.as_deref() == Some(selected))
    {
        choices.push((Some(selected.to_owned()), tr("Unavailable output"), false));
    }
    choices
}

fn output_projection_matches(controls: &playback::ControlsView, id: Option<&str>) -> bool {
    is_physical_output(&controls.playback_output) && controls.audio_output.as_deref() == id
}

fn local_output_signal(shell: &Shell, id: Option<&str>) -> Option<String> {
    if !is_physical_output(&shell.products.playback.playback_output())
        || shell.settings.current.borrow().playback.audio_output.as_deref() != id
    {
        return None;
    }
    let player = shell.player_ui.selected_playback()?;
    // Settings are committed before the backend publishes its new output. Never attach
    // the previous device's negotiated format to a newly selected device.
    if !output_projection_matches(&player.controls, id)
        || matches!(
            player.transport.effective_state(),
            playback::TransportStatus::Stopped | playback::TransportStatus::Failed
        )
    {
        return None;
    }
    let current = player.transport.current.as_ref()?;
    let stream = current.stream.as_ref()?;
    // A backend may report a verdict before it reports the output format. Do not fill it
    // in with the source's bit depth, sample rate, or the output's probed capabilities.
    stream.held_format.as_ref()?;
    presentation::output_check(Some(current))
}

pub(crate) fn update_local_output_button(shell: &Shell) {
    let button = &shell.player_ui.views.player_controls.local_output_button;
    let local = is_physical_output(&shell.products.playback.playback_output());
    let selected = shell.settings.current.borrow().playback.audio_output.clone();
    let choices = local_output_options(&shell.player_ui.controls.audio_outputs.borrow(), selected.as_deref());
    let name = choices.iter().find(|(id, _, _)| id == &selected).map(|(_, title, _)| title.as_str());
    let icon = local_output_icon(selected.as_ref().and(name));
    if button.icon_name().as_deref() != Some(icon) {
        button.set_icon_name(icon);
    }
    button.set_sensitive(local);
    let picker = shell.player_ui.controls.local_output_picker.borrow().clone();
    if let Some(picker) = picker {
        if let Some(popover) = picker.popover.upgrade() {
            if local && popover.is_mapped() {
                picker.refresh(shell);
            } else if !local {
                popover.popdown();
            }
        }
    }
    let tooltip = if local {
        let mut title = format!("{} · {}", tr("Audio output"), name.unwrap_or(""));
        if choices.iter().any(|(id, _, available)| id == &selected && *available)
            && let Some(signal) = local_output_signal(shell, selected.as_deref())
        {
            title.push_str(&format!("\n{}: {signal}", tr("Negotiated output")));
        }
        title
    } else {
        tr("Local audio output is unavailable while casting")
    };
    if button.tooltip_text().as_deref() != Some(tooltip.as_str()) {
        button.set_tooltip_text(Some(&tooltip));
    }
    // Pressed styling belongs exclusively to the mapped popup, not the device.
    let open = shell.player_ui.controls.local_output_picker.borrow().as_ref()
        .and_then(|picker| picker.popover.upgrade())
        .is_some_and(|popover| popover.is_mapped());
    if button.has_css_class("active-toggle") != (local && open) { set_active(button, local && open); }
}

type LocalOutputChoice = (Option<String>, String, bool);

struct LocalOutputRow {
    choice: LocalOutputChoice,
    row: adw::ActionRow,
    check: gtk::Image,
    rendered: RefCell<Option<(LocalOutputMark, String)>>,
}

/// One live list for this presentation. Keep its rows and scroll position on
/// selection/transport updates; rebuild only when the device inventory changes.
pub(super) struct LocalOutputPicker {
    popover: gtk::glib::WeakRef<gtk::Popover>,
    list: gtk::ListBox,
    scroller: gtk::ScrolledWindow,
    rows: RefCell<Vec<LocalOutputRow>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum LocalOutputMark { None, Confirmed, Pending, Unavailable }

fn local_output_mark(
    id: Option<&str>, available: bool, requested: Option<&str>,
    projected: Option<&playback::ControlsView>,
) -> LocalOutputMark {
    if available && projected.is_some_and(|controls| output_projection_matches(controls, id)) {
        LocalOutputMark::Confirmed
    } else if id == requested {
        if available { LocalOutputMark::Pending } else { LocalOutputMark::Unavailable }
    } else {
        LocalOutputMark::None
    }
}

fn local_output_allowed(output: &PlaybackOutput, discovered: &[AudioOutput], id: Option<&str>) -> bool {
    is_physical_output(output) && id.is_none_or(|id| {
        !id.is_empty() && discovered.iter().any(|device| device.id == id)
    })
}

impl LocalOutputPicker {
    fn new(shell: &Rc<Shell>, popover: &gtk::Popover) -> (Rc<Self>, gtk::Box) {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let width = shell.chrome.window.width();
        content.set_width_request(if width > 0 { (width - 32).clamp(1, 300) } else { 300 });
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        header.append(&gtk::Image::from_icon_name("rufin-audio-x-generic-symbolic"));
        let title = gtk::Label::new(Some(&tr("Audio output")));
        title.set_xalign(0.0);
        title.set_hexpand(true);
        title.add_css_class("heading");
        header.append(&title);
        let settings = gtk::Button::builder().icon_name("rufin-preferences-system-symbolic").build();
        settings.add_css_class("flat");
        settings.set_tooltip_text(Some(&tr("Bit-perfect settings")));
        settings.update_property(&[gtk::accessible::Property::Label(&tr("Bit-perfect settings"))]);
        let weak_shell = Rc::downgrade(shell);
        let weak_popover = popover.downgrade();
        settings.connect_clicked(move |_| {
            if let Some(popover) = weak_popover.upgrade() { popover.popdown(); }
            if let Some(shell) = weak_shell.upgrade() {
                crate::preferences::preferences::present_bit_perfect_settings(&shell);
            }
        });
        header.append(&settings);
        let close = gtk::Button::builder().icon_name("rufin-window-close-symbolic").build();
        close.add_css_class("flat");
        close.set_tooltip_text(Some(&tr("Close")));
        close.update_property(&[gtk::accessible::Property::Label(&tr("Close"))]);
        let weak_popover = popover.downgrade();
        close.connect_clicked(move |_| {
            if let Some(popover) = weak_popover.upgrade() { popover.popdown(); }
        });
        header.append(&close);
        content.append(&header);
        content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

        // The selected device's bit-perfect state follows the same owner as
        // the general playback settings. No additional output selector.
        let processing = adw::PreferencesGroup::new();
        let bit_perfect = adw::ActionRow::builder()
            .title(tr("Bit-perfect playback"))
            .use_markup(false)
            .visible(false)
            .build();
        let switch = gtk::Switch::builder().valign(gtk::Align::Center).build();
        switch.update_property(&[gtk::accessible::Property::Label(&tr("Bit-perfect playback"))]);
        // Keep the existing warning about exclusive access available before toggling.
        switch.set_tooltip_text(Some(&rufin_core::settings::presentation::bit_perfect_tip()));
        bit_perfect.add_suffix(&switch);
        bit_perfect.set_activatable_widget(Some(&switch));
        processing.add(&bit_perfect);
        content.append(&processing);
        bind_bit_perfect_row(shell, &content, &bit_perfect, &switch);
        let weak = Rc::downgrade(&shell.player_ui);
        bit_perfect.connect_visible_notify(move |_| {
            if let Some(player) = weak.upgrade() { player.sync_dock_instrument_anchors(); }
        });
        let weak = Rc::downgrade(&shell.player_ui);
        bit_perfect.connect_notify_local(Some("subtitle"), move |_, _| {
            if let Some(player) = weak.upgrade() { player.sync_dock_instrument_anchors(); }
        });

        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("boxed-list");
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .max_content_height(320)
            .propagate_natural_height(true)
            .build();
        scroller.set_child(Some(&list));
        content.append(&scroller);
        let picker = Rc::new(Self {
            popover: popover.downgrade(), list, scroller,
            rows: RefCell::new(Vec::new()),
        });
        picker.refresh(shell);
        (picker, content)
    }

    fn refresh(&self, shell: &Shell) {
        let requested = shell.settings.current.borrow().playback.audio_output.clone();
        let mut choices = local_output_options(&shell.player_ui.controls.audio_outputs.borrow(), requested.as_deref());
        // Keep a disconnected device's known name for this open session.
        {
            let rows = self.rows.borrow();
            for choice in &mut choices {
                if !choice.2 && let Some(previous) = rows.iter().find(|row| row.choice.0 == choice.0) {
                    choice.1 = previous.choice.1.clone();
                }
            }
        }
        let rebuild = !self.rows.borrow().iter().map(|row| &row.choice).eq(choices.iter());
        if rebuild {
            let adjustment = self.scroller.vadjustment();
            let scroll = adjustment.value();
            let focus = self.rows.borrow().iter().find(|row| row.row.has_focus())
                .map(|row| row.choice.0.clone());
            while let Some(child) = self.list.first_child() { self.list.remove(&child); }
            let mut rows = Vec::new();
            for choice in choices {
                let (id, name, available) = &choice;
                let row = adw::ActionRow::builder()
                    .title(gtk::glib::markup_escape_text(name))
                    .title_lines(1).subtitle_lines(1)
                    .activatable(*available).sensitive(*available)
                    .build();
                row.add_css_class("playback-output-row");
                row.add_prefix(&gtk::Image::from_icon_name(local_output_icon(id.as_ref().map(|_| name.as_str()))));
                let check = gtk::Image::from_icon_name("rufin-object-select-symbolic");
                check.set_opacity(0.0);
                row.add_suffix(&check);
                let weak_shell = shell.player_ui.shell().map(|shell| Rc::downgrade(&shell));
                let weak_popover = self.popover.clone();
                let id = id.clone();
                row.connect_activated(move |_| {
                    let Some(shell) = weak_shell.as_ref().and_then(|weak| weak.upgrade()) else { return };
                    let Some(popover) = weak_popover.upgrade().filter(|popover| popover.is_mapped()) else { return };
                    let current = shell.player_ui.controls.local_output_picker.borrow().as_ref()
                        .and_then(|picker| picker.popover.upgrade());
                    if current.as_ref() != Some(&popover) { return; }
                    if !local_output_allowed(&shell.products.playback.playback_output(),
                        &shell.player_ui.controls.audio_outputs.borrow(), id.as_deref())
                    {
                        shell.control_feedback.show_feedback_toast(tr("Unavailable output"));
                        request_audio_output_refresh(&shell);
                        return;
                    }
                    // Do not dismiss the list: the confirmed projection updates the check.
                    shell.player_ui.update_playback_settings(|settings| settings.audio_output = id.clone());
                    update_local_output_button(&shell);
                    request_audio_output_refresh(&shell);
                });
                self.list.append(&row);
                if focus.as_ref() == Some(&choice.0) && choice.2 { row.grab_focus(); }
                rows.push(LocalOutputRow { choice, row, check, rendered: RefCell::new(None) });
            }
            self.rows.replace(rows);
            // Selection is not a rebuild. On hotplug, keep the previous viewport
            // as far as the new list allows after GTK computes its new bounds.
            let weak = self.scroller.downgrade();
            gtk::glib::idle_add_local_once(move || {
                if let Some(scroller) = weak.upgrade() {
                    let adj = scroller.vadjustment();
                    adj.set_value(scroll.clamp(adj.lower(), (adj.upper() - adj.page_size()).max(adj.lower())));
                }
            });
            shell.player_ui.sync_dock_instrument_anchors();
        }
        let projection = shell.products.playback.updates.current();
        let confirmed = projection.as_ref().map(|view| &view.controls);
        for LocalOutputRow { choice: (id, name, available), row, check, rendered } in self.rows.borrow().iter() {
            let mark = local_output_mark(id.as_deref(), *available, requested.as_deref(), confirmed);
            let subtitle = match mark {
                LocalOutputMark::Confirmed => local_output_signal(shell, id.as_deref())
                    .unwrap_or_else(|| tr("Output format not reported")),
                LocalOutputMark::Pending => tr("Applying audio output…"),
                LocalOutputMark::Unavailable => tr("Unavailable output"),
                LocalOutputMark::None => String::new(),
            };
            if rendered.borrow().as_ref().is_some_and(|(shown, text)| *shown == mark && text == &subtitle) {
                continue;
            }
            let active = mark == LocalOutputMark::Confirmed;
            if active { row.add_css_class("selected-output"); } else { row.remove_css_class("selected-output"); }
            row.update_state(&[gtk::accessible::State::Selected(Some(active))]);
            check.set_opacity(if active { 1.0 } else { 0.0 });
            row.set_subtitle(&gtk::glib::markup_escape_text(&subtitle));
            let tooltip = if subtitle.is_empty() { name.clone() } else { format!("{name}\n{subtitle}") };
            row.set_tooltip_text(Some(&tooltip));
            rendered.replace(Some((mark, subtitle)));
        }
    }
}

fn local_output_list_cap(budget: i32, header: i32) -> i32 {
    (budget.saturating_sub(header).saturating_sub(16)).clamp(1, 320)
}

/// Keep the header visible when the list fits and scroll only the device list
/// under a height budget. The outer dock scroller is a tiny-window fallback.
pub(super) fn fit_local_output_popover(popover: &gtk::Popover, total: i32) {
    let Some(child) = popover.child() else { return };
    let frame = super::dock_layout::FRAME;
    let (content, outer) = if let Ok(outer) = child.clone().downcast::<gtk::ScrolledWindow>() {
        let Some(content) = outer.child().and_downcast::<gtk::Box>() else { return };
        (content, Some(outer))
    } else {
        let Ok(content) = child.downcast::<gtk::Box>() else { return };
        (content, None)
    };
    let budget = (total - frame).max(1);
    let header = std::iter::successors(content.first_child(), gtk::Widget::next_sibling)
        .filter(|widget| widget.is_visible() && !widget.is::<gtk::ScrolledWindow>())
        .map(|widget| widget.measure(gtk::Orientation::Vertical, -1).1 + content.spacing())
        .sum();
    if let Some(list) = content.last_child().and_downcast::<gtk::ScrolledWindow>() {
        let cap = local_output_list_cap(budget, header);
        if list.max_content_height() != cap { list.set_max_content_height(cap); }
    }
    if let Some(outer) = outer {
        if outer.min_content_height() != -1 { outer.set_min_content_height(-1); }
        if outer.max_content_height() != budget { outer.set_max_content_height(budget); }
    }
}

pub(super) fn fit_legacy_local_output(player: &crate::player::PlayerUi) {
    if player.quad_dock_active() { return; }
    let Some(shell) = player.shell() else { return };
    let Some(popover) = player.controls.local_output_picker.borrow().as_ref()
        .and_then(|picker| picker.popover.upgrade()) else { return };
    let Some(anchor) = popover.parent() else { return };
    let Some(bounds) = anchor.compute_bounds(&shell.chrome.window) else { return };
    if let Some(content) = popover.child() {
        let width = shell.chrome.window.width();
        if width > 0 {
            let width = (width - 32).clamp(1, 300);
            if content.width_request() != width { content.set_width_request(width); }
            if let Some(inner) = content.downcast_ref::<gtk::ScrolledWindow>().and_then(|scroll| scroll.child()) {
                if inner.width_request() != width { inner.set_width_request(width); }
            }
        }
    }
    let rect = gtk::gdk::Rectangle::new(anchor.width() / 2, -super::dock_layout::GAP, 1, 1);
    let (has_anchor, old) = popover.pointing_to();
    if !has_anchor || (old.x(), old.y(), old.width(), old.height()) != (rect.x(), rect.y(), rect.width(), rect.height()) {
        popover.set_pointing_to(Some(&rect));
    }
    fit_local_output_popover(&popover, (bounds.y() as i32 - super::dock_layout::GAP).max(1));
}

fn forget_local_output(shell: &Shell, popover: &gtk::Popover) {
    let slot = &shell.player_ui.controls.local_output_picker;
    let matches = slot.borrow().as_ref().and_then(|picker| picker.popover.upgrade())
        .is_some_and(|current| current == *popover);
    if matches {
        slot.take();
        if let Some(anchor) = popover.parent().and_downcast::<gtk::Button>() {
            set_active(&anchor, false);
        }
    }
}

/// One click on the inline hardware-output button opens this list over the bottom bar.
pub(crate) fn present_local_output_popover(anchor: &gtk::Button, shell: &Rc<Shell>) {
    if !is_physical_output(&shell.products.playback.playback_output()) { return; }
    let player = &shell.player_ui;
    let existing = player.controls.local_output_picker.borrow().as_ref()
        .and_then(|picker| picker.popover.upgrade());
    if let Some(existing) = existing {
        existing.popdown();
        return;
    }
    let quad = player.quad_dock_active();
    let popover = gtk::Popover::new();
    popover.add_css_class("freequency-local-output-popover");
    popover.set_position(gtk::PositionType::Top);
    popover.set_has_arrow(false);
    popover.set_autohide(!quad);
    popover.set_parent(anchor);
    let (picker, content) = LocalOutputPicker::new(shell, &popover);
    player.controls.local_output_picker.replace(Some(picker));
    let host = if quad {
        crate::player::PlayerUi::dock_aux_host(&content)
    } else {
        gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .child(&content)
            .build()
    };
    host.set_propagate_natural_height(true);
    popover.set_child(Some(&host));
    if quad {
        player.register_dock_aux(&popover, true);
    } else {
        fit_legacy_local_output(player);
    }

    let task = Rc::new(RefCell::new(None::<gtk::glib::JoinHandle<()>>));
    let running = task.clone();
    let weak_shell = Rc::downgrade(shell);
    let weak_anchor = anchor.downgrade();
    popover.connect_map(move |_| {
        let (Some(shell), Some(anchor)) = (weak_shell.upgrade(), weak_anchor.upgrade()) else { return };
        set_active(&anchor, true);
        request_audio_output_refresh(&shell);
        let weak_shell = Rc::downgrade(&shell);
        let next = gtk::glib::spawn_future_local(async move {
            loop {
                gtk::glib::timeout_future(AUDIO_OUTPUT_REFRESH_INTERVAL).await;
                let Some(shell) = weak_shell.upgrade() else { break };
                request_audio_output_refresh(&shell);
            }
        });
        if let Some(previous) = running.replace(Some(next)) { previous.abort(); }
    });
    let weak_shell = Rc::downgrade(shell);
    popover.connect_unmap(move |popover| {
        if let Some(task) = task.take() { task.abort(); }
        if let Some(shell) = weak_shell.upgrade() { forget_local_output(&shell, popover); }
        let popover = popover.clone();
        gtk::glib::idle_add_local_once(move || {
            if !popover.is_mapped() && popover.parent().is_some() { popover.unparent(); }
        });
    });
    let weak_shell = Rc::downgrade(shell);
    popover.connect_closed(move |popover| {
        if let Some(shell) = weak_shell.upgrade() { forget_local_output(&shell, popover); }
        if popover.parent().is_some() { popover.unparent(); }
    });
    // Settings or backend feedback may update independently of the picker.
    let weak_shell = Rc::downgrade(shell);
    shell.settings.refresh_while_mapped(&content, move |_| {
        if let Some(shell) = weak_shell.upgrade() { update_local_output_button(&shell); }
    });
    let checked = player.controls.output_check.subscribe();
    let weak_shell = Rc::downgrade(shell);
    follow_while_mapped(&content, move || checked.clone(), move |_| {
        if let Some(shell) = weak_shell.upgrade() { update_local_output_button(&shell); }
    });
    popover.popup();
    if quad { player.sync_dock_instrument_anchors(); }
    let weak = popover.downgrade();
    let weak_shell = Rc::downgrade(shell);
    gtk::glib::idle_add_local_once(move || {
        if let Some(popover) = weak.upgrade() && !popover.is_mapped() {
            if let Some(shell) = weak_shell.upgrade() { forget_local_output(&shell, &popover); }
            if popover.parent().is_some() { popover.unparent(); }
        }
    });
}

/// A delayed menu event must not send a stale index or affect a cast route.
#[cfg(any(target_os = "windows", test))]
fn tray_output_allowed(output: &PlaybackOutput, discovered: &[AudioOutput], id: Option<&str>) -> bool {
    local_output_allowed(output, discovered, id)
}

/// Tray uses the same physical-output and availability rules as the picker.
#[cfg(target_os = "windows")]
pub(crate) fn select_tray_audio_output(shell: &Rc<Shell>, id: Option<String>) {
    let output = shell.products.playback.playback_output();
    if !is_physical_output(&output) {
        return;
    }
    let available = tray_output_allowed(
        &output,
        &shell.player_ui.controls.audio_outputs.borrow(),
        id.as_deref(),
    );
    if available {
        shell.player_ui.update_playback_settings(|settings| settings.audio_output = id);
        update_local_output_button(shell);
    }
    // Refresh the shared cache on demand. A disconnected output must not be
    // silently redirected to another choice, and casting must stay untouched.
    request_audio_output_refresh(shell);
    shell.refresh_tray_audio_outputs();
}

/// System default, then the listed devices.
pub(crate) fn playback_output_options(discovered: &[AudioOutput]) -> AudioOutputOptions {
    let mut outputs = vec![(None, tr("System default"))];
    outputs.extend(
        discovered
            .iter()
            .map(|output| (Some(output.id.clone()), output.name.clone())),
    );
    outputs
}

/// The Bit-perfect row beside an output choice: the selected output's switch, under its title the
/// check of it while one runs or why it failed, and while it is on what the playing stream gets;
/// or that a device must be chosen first. It follows `choice`, which shows whenever the row may:
/// a hidden row is never mapped.
pub fn bind_bit_perfect_row(
    shell: &Rc<Shell>,
    choice: &impl IsA<gtk::Widget>,
    row: &adw::ActionRow,
    switch: &gtk::Switch,
) {
    let syncing = Rc::new(Cell::new(false));
    let show = {
        let shell = Rc::downgrade(shell);
        let row = row.downgrade();
        let switch = switch.downgrade();
        let syncing = Rc::clone(&syncing);
        Rc::new(move |playback: &PlaybackSettings| {
            let (Some(shell), Some(row), Some(switch)) =
                (shell.upgrade(), row.upgrade(), switch.upgrade())
            else {
                return;
            };
            let outputs = shell.player_ui.controls.audio_outputs.borrow().clone();
            let choice = bit_perfect_choice(playback, &outputs);
            row.set_visible(choice != BitPerfectChoice::Hidden);
            let switchable = matches!(
                choice,
                BitPerfectChoice::NotSetUp | BitPerfectChoice::Off | BitPerfectChoice::On
            );
            switch.set_visible(switchable);
            syncing.set(true);
            switch.set_active(choice == BitPerfectChoice::On);
            syncing.set(false);
            let selected = playback.audio_output.as_deref();
            let view = selected.filter(|_| switchable).and_then(|selected| {
                shell
                    .products
                    .playback
                    .bit_perfect_outputs(outputs)
                    .into_iter()
                    .find(|view| view.output == selected)
            });
            let line = if choice == BitPerfectChoice::ChooseDevice {
                Some(presentation::VerdictLine {
                    label: tr("Choose a device for bit-perfect playback"),
                    tone: presentation::VerdictTone::Plain,
                    detail: None,
                })
            } else {
                let current = shell.player_ui.selected_playback();
                presentation::bit_perfect_row_line(
                    view.as_ref(),
                    current
                        .as_ref()
                        .and_then(|view| view.transport.current.as_ref()),
                )
            };
            // The status takes the theme's success color while every sample arrives unchanged,
            // and its warning color while they change.
            let tone = line.as_ref().map(|line| line.tone);
            for (class, shown) in [
                (
                    "bit-perfect-unchanged",
                    presentation::VerdictTone::Unchanged,
                ),
                ("bit-perfect-altered", presentation::VerdictTone::Altered),
            ] {
                if tone == Some(shown) {
                    row.add_css_class(class);
                } else {
                    row.remove_css_class(class);
                }
            }
            row.set_subtitle(&line.map(|line| line.text()).unwrap_or_default());
        })
    };
    let settings_show = Rc::clone(&show);
    shell
        .settings
        .refresh_while_mapped(choice, move |settings| settings_show(&settings.playback));
    // The listing says which outputs can be held, the check how it goes, and the playing stream
    // what it gets.
    let refresh = {
        let shell = Rc::downgrade(shell);
        move || {
            if let Some(shell) = shell.upgrade() {
                let playback = shell.settings.current.borrow().playback.clone();
                show(&playback);
            }
        }
    };
    let controls = &shell.player_ui.controls;
    let listed = controls.audio_output_refresh_running.subscribe();
    let listed_refresh = refresh.clone();
    follow_while_mapped(choice, move || listed.clone(), move |_| listed_refresh());
    let checked = controls.output_check.subscribe();
    let checked_refresh = refresh.clone();
    follow_while_mapped(choice, move || checked.clone(), move |_| checked_refresh());
    let setting_up = controls.output_setup.subscribe();
    follow_while_mapped(choice, move || setting_up.clone(), move |_| refresh());
    let weak = Rc::downgrade(shell);
    switch.connect_active_notify(move |switch| {
        if syncing.get() {
            return;
        }
        let Some(shell) = weak.upgrade() else { return };
        let playback = shell.settings.current.borrow().playback.clone();
        let Some(output) = playback.audio_output.clone() else {
            return;
        };
        let on = switch.is_active();
        // An output never checked is checked first and turns on once that passes: the switch
        // shows the saved state until then.
        if on
            && bit_perfect_choice(&playback, &shell.player_ui.controls.audio_outputs.borrow())
                == BitPerfectChoice::NotSetUp
        {
            syncing.set(true);
            switch.set_active(false);
            syncing.set(false);
        }
        shell.products.playback.set_bit_perfect(output, on);
    });
}

fn audio_output_index(
    outputs: &[(Option<String>, String)],
    selected: Option<&str>,
) -> Option<usize> {
    outputs.iter().position(|(id, _)| id.as_deref() == selected)
}

fn adjacent_audio_output_index(
    output_count: usize,
    current: usize,
    direction: isize,
) -> Option<usize> {
    (output_count >= 2)
        .then(|| (current as isize + direction).rem_euclid(output_count as isize) as usize)
}

#[cfg(test)]
mod tests {
    use super::{adjacent_audio_output_index, audio_output_index, local_output_icon, local_output_options, playback_output_options};

    #[test]
    fn freequency_local_output_marks_follow_projection_not_request_alone() {
        use super::{LocalOutputMark, local_output_mark};
        let controls = playback::ControlsView {
            audio_output: Some("old".into()), ..Default::default()
        };
        assert_eq!(local_output_mark(Some("new"), true, Some("new"), Some(&controls)), LocalOutputMark::Pending);
        assert_eq!(local_output_mark(Some("old"), true, Some("new"), Some(&controls)), LocalOutputMark::Confirmed);
        assert_eq!(local_output_mark(Some("other"), true, Some("new"), Some(&controls)), LocalOutputMark::None);
        assert_eq!(local_output_mark(Some("old"), true, Some("old"), Some(&controls)), LocalOutputMark::Confirmed);
        assert_eq!(local_output_mark(Some("old"), false, Some("old"), Some(&controls)), LocalOutputMark::Unavailable);
        assert_eq!(local_output_mark(None, true, None, None), LocalOutputMark::Pending);
        let default = playback::ControlsView::default();
        assert_eq!(local_output_mark(None, true, None, Some(&default)), LocalOutputMark::Confirmed);
    }

    #[test]
    fn freequency_local_output_height_leaves_header_and_caps_list_only() {
        assert_eq!(super::local_output_list_cap(600, 36), 320);
        assert_eq!(super::local_output_list_cap(180, 36), 128);
        assert_eq!(super::local_output_list_cap(20, 36), 1);
        assert_eq!(super::local_output_list_cap(300, 80), 204);
    }

    #[test]
    fn freequency_tray_output_guard_rejects_removed_devices_and_casting() {
        use playback::{AudioOutput, PlaybackOutput, StreamKind, StreamOutput};
        let devices = [
            AudioOutput { id: "first".into(), name: "Same name".into(), holdable: false },
            AudioOutput { id: "second".into(), name: "Same name".into(), holdable: true },
        ];
        let local = PlaybackOutput::Local;
        assert!(super::tray_output_allowed(&local, &devices, None));
        assert!(super::tray_output_allowed(&local, &devices, Some("first")));
        assert!(super::tray_output_allowed(&local, &devices, Some("second")));
        assert!(!super::tray_output_allowed(&local, &devices[1..], Some("first")));
        assert!(!super::tray_output_allowed(&local, &devices, Some("")));
        let cast = PlaybackOutput::Stream(StreamOutput {
            id: "stream".into(), name: "Consumer".into(), kind: StreamKind::Renderer,
        });
        assert!(!super::tray_output_allowed(&cast, &devices, None));
        assert!(!super::tray_output_allowed(&cast, &devices, Some("first")));
    }

    #[test]
    fn hardware_selector_excludes_browser_and_renderer_streams() {
        assert!(super::is_physical_output(&playback::PlaybackOutput::Local));
        for kind in [playback::StreamKind::Browser, playback::StreamKind::Renderer] {
            let output = playback::PlaybackOutput::Stream(playback::StreamOutput {
                id: "stream".into(), name: "Consumer".into(), kind,
            });
            assert!(output.is_local()); // the host runs the engine
            assert!(!super::is_physical_output(&output));
        }
    }

    #[test]
    fn old_output_projection_does_not_label_a_new_device() {
        let controls = playback::ControlsView {
            audio_output: Some("previous".into()),
            ..Default::default()
        };
        assert!(super::output_projection_matches(&controls, Some("previous")));
        assert!(!super::output_projection_matches(&controls, Some("new")));
        assert!(!super::output_projection_matches(&controls, None));
    }

    #[test]
    fn local_selector_preserves_missing_configured_devices() {
        let choices = local_output_options(&[], Some("missing"));
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].0, None);
        assert!(choices[0].2);
        assert_eq!(choices[1].0.as_deref(), Some("missing"));
        assert!(!choices[1].2);
    }

    #[test]
    fn device_icon_only_uses_recognizable_name_hints() {
        assert_eq!(local_output_icon(Some("Headphones (USB)")), "rufin-audio-headphones-symbolic");
        assert_eq!(local_output_icon(Some("Speakers (Realtek)")), "rufin-speaker-front-symbolic");
        assert_eq!(local_output_icon(Some("HDMI")), "rufin-video-display-symbolic");
        assert_eq!(local_output_icon(Some("Unknown DAC")), "rufin-audio-x-generic-symbolic");
    }

    #[test]
    fn unavailable_selected_output_does_not_mark_system_default_active() {
        let outputs = playback_output_options(&[]);

        assert_eq!(audio_output_index(&outputs, None), Some(0));
        assert_eq!(audio_output_index(&outputs, Some("gst-device:gone")), None);
    }

    #[test]
    fn audio_output_cycle_wraps_in_both_directions() {
        assert_eq!(adjacent_audio_output_index(3, 0, -1), Some(2));
        assert_eq!(adjacent_audio_output_index(3, 2, 1), Some(0));
        assert_eq!(adjacent_audio_output_index(1, 0, 1), None);
    }
}
