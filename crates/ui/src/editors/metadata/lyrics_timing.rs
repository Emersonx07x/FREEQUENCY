//! Timing edits operate on the same draft as Original, not the playing track.
use adw::prelude::*;
use localization::{tr, tr_with};
use std::{cell::{Cell, RefCell}, collections::HashSet, rc::Rc};
use super::Editor;

#[derive(Debug, Default, PartialEq, Eq)]
struct TimingWarnings {
    duplicates: usize,
    out_of_order: usize,
    invalid: usize,
}

/// Inspect explicit leading line times in source order. Repeated times and
/// repeated-line LRC syntax may be intentional: report, never rewrite or sort.
fn timing_warnings(text: &str) -> TimingWarnings {
    let mut warnings = TimingWarnings::default();
    let mut seen = HashSet::new();
    let mut previous = None;
    for line in text.lines() {
        let mut rest = line.trim_start();
        while let Some(open) = rest.strip_prefix('[') {
            if !open.starts_with(|c: char| c.is_ascii_digit()) {
                break;
            }
            let Some((time, tail)) = open.split_once(']') else {
                warnings.invalid += 1;
                break;
            };
            // Bound the numeric token before using the shared LRC parser.
            let parsed = (time.len() <= 16)
                .then(|| rufin_core::lyrics::parse_lyrics_time(time))
                .flatten();
            if let Some(time) = parsed {
                if !seen.insert(time) {
                    warnings.duplicates += 1;
                }
                if previous.is_some_and(|previous| time < previous) {
                    warnings.out_of_order += 1;
                }
                previous = Some(time);
            } else {
                warnings.invalid += 1;
            }
            rest = tail.trim_start();
        }
    }
    warnings
}

pub(super) struct TimingControls {
    page: gtk::Box,
    view: gtk::TextView,
    mark: gtk::Button,
    play_pause: gtk::Button,
    play_pause_expected: Rc<Cell<Option<bool>>>,
    status: gtk::Label,
    subscription: Rc<RefCell<Option<gtk::glib::JoinHandle<()>>>>,
}

impl Drop for TimingControls {
    fn drop(&mut self) {
        if let Some(task) = self.subscription.borrow_mut().take() {
            task.abort();
        }
    }
}

fn mark_position(editor: &Editor) -> Option<u64> {
    if editor.busy.get() {
        return None;
    }
    let model = editor.model();
    editor.playback.metadata_lyrics_position(model.selected_track_uri().ok()?)
}

fn playing(editor: &Editor) -> Option<bool> {
    if editor.busy.get() { return None; }
    let model = editor.model();
    editor.playback.metadata_lyrics_playing(model.selected_track_uri().ok()?)
}

fn refresh_play_pause(button: &gtk::Button, expected: &Cell<Option<bool>>, editor: &Editor) {
    let state = playing(editor);
    expected.set(state);
    button.set_sensitive(state.is_some());
    let label = if state == Some(true) { tr("Pause") } else { tr("Play") };
    if button.label().as_deref() != Some(label.as_str()) {
        button.set_label(&label);
    }
}

fn timed_line(line: &str, position: u64) -> Option<String> {
    let text = line.trim_start();
    // A multi-time line, metadata or enhanced word timing requires manual
    // editing: never remove or silently reinterpret those timestamps.
    if text.is_empty() || text.contains('<') {
        return None;
    }
    let words = if let Some(tag) = text.strip_prefix('[') {
        let (time, words) = tag.split_once(']')?;
        rufin_core::lyrics::parse_lyrics_time(time)?;
        if words.trim_start().starts_with('[') || words.trim().is_empty() {
            return None;
        }
        words
    } else {
        text
    };
    let whitespace = &line[..line.len() - text.len()];
    Some(format!(
        "{whitespace}[{:02}:{:02}.{:03}]{words}",
        position / 60_000, position / 1_000 % 60, position % 1_000,
    ))
}

impl TimingControls {
    pub(super) fn refresh(&self, editor: &Editor) {
        self.mark.set_sensitive(self.view.is_editable() && mark_position(editor).is_some());
        refresh_play_pause(&self.play_pause, &self.play_pause_expected, editor);
    }

    pub(super) fn connect(&self, editor: &Rc<Editor>) {
        let refresh: Rc<dyn Fn()> = Rc::new({
            let editor = Rc::downgrade(editor);
            let view = self.view.downgrade();
            let mark = self.mark.downgrade();
            let play_pause = self.play_pause.downgrade();
            let expected = self.play_pause_expected.clone();
            move || {
                if let (Some(editor), Some(view), Some(mark), Some(play_pause)) =
                    (editor.upgrade(), view.upgrade(), mark.upgrade(), play_pause.upgrade())
                {
                    let allowed = view.is_editable() && mark_position(&editor).is_some();
                    if mark.is_sensitive() != allowed {
                        mark.set_sensitive(allowed);
                    }
                    refresh_play_pause(&play_pause, &expected, &editor);
                }
            }
        });
        let update = refresh.clone();
        self.view.connect_editable_notify(move |_| update());

        // Use the existing playback publication stream only while the timing
        // page is mapped. No polling or independent playback session.
        let update = refresh.clone();
        let subscription = self.subscription.clone();
        let playback = editor.playback.clone();
        self.page.connect_map(move |_| {
            if let Some(task) = subscription.borrow_mut().take() {
                task.abort();
            }
            update();
            let mut updates = playback.updates.subscribe();
            let update = update.clone();
            let task = gtk::glib::spawn_future_local(async move {
                while updates.recv().await.is_ok() {
                    update();
                }
            });
            subscription.replace(Some(task));
        });
        let subscription = self.subscription.clone();
        let status = self.status.downgrade();
        self.page.connect_unmap(move |_| {
            if let Some(task) = subscription.borrow_mut().take() {
                task.abort();
            }
            if let Some(status) = status.upgrade() {
                super::lyrics::stable_notice(&status, "");
            }
        });
        refresh();

        let weak = Rc::downgrade(editor);
        let expected = self.play_pause_expected.clone();
        self.play_pause.connect_clicked(move |_| {
            let Some(editor) = weak.upgrade() else { return; };
            let Some(expected_playing) = expected.get() else { return; };
            if playing(&editor) != Some(expected_playing) { return; }
            let model = editor.model();
            if let Ok(target) = model.selected_track_uri() {
                editor.playback.metadata_lyrics_play_pause(target, expected_playing);
            }
        });

        let weak = Rc::downgrade(editor);
        let view = self.view.downgrade();
        let status = self.status.downgrade();
        self.mark.connect_clicked(move |_| {
            let (Some(editor), Some(view), Some(status)) =
                (weak.upgrade(), view.upgrade(), status.upgrade())
            else { return };
            // Recheck at the click even if the last event enabled the button.
            let Some(position) = mark_position(&editor).filter(|_| view.is_editable() && view.is_sensitive()) else {
                super::lyrics::stable_notice(&status, &tr("Play or pause the track being edited to mark its lyrics."));
                return;
            };
            let buffer = view.buffer();
            let (all_start, all_end) = buffer.bounds();
            let text = buffer.text(&all_start, &all_end, false);
            // Raw LRC offset tags change the mapping from text to playback.
            // Do not guess their sign or strip them from the user's draft.
            let offset_tag = text.lines().any(|line| {
                line.trim_start().trim_start_matches('\u{feff}').get(..8)
                    .is_some_and(|tag| tag.eq_ignore_ascii_case("[offset:"))
            });
            let mut start = buffer.iter_at_offset(buffer.cursor_position());
            start.set_line_offset(0);
            let mut end = start;
            if !end.ends_line() {
                end.forward_to_line_end();
            }
            let line = buffer.text(&start, &end, false);
            let Some(replacement) = (!offset_tag).then(|| timed_line(&line, position)).flatten() else {
                super::lyrics::stable_notice(&status, &tr("Select a plain or single-timestamp line without a raw offset tag."));
                return;
            };
            if replacement != line.as_str() {
                buffer.begin_user_action();
                buffer.delete(&mut start, &mut end);
                buffer.insert(&mut start, &replacement);
                buffer.end_user_action();
            }
            // Continue with the next line, without seeking or changing play/pause.
            if start.forward_line() {
                buffer.place_cursor(&start);
            }
            super::lyrics::stable_notice(&status, "");
        });
    }
}

pub(super) fn mount(tabs: &gtk::Stack, editor: &crate::widgets::lyrics_editor::LyricsEditor) -> TimingControls {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let undo = gtk::Button::with_label(&tr("Undo"));
    let redo = gtk::Button::with_label(&tr("Redo"));
    actions.append(&undo);
    actions.append(&redo);
    let mark = gtk::Button::with_label(&tr("Time line"));
    mark.set_sensitive(false);
    mark.set_tooltip_text(Some(&tr("Play or pause the track being edited to mark its lyrics.")));
    actions.append(&mark);
    let play_pause = gtk::Button::with_label(&tr("Play"));
    play_pause.set_sensitive(false);
    actions.append(&play_pause);
    let action_scroll = gtk::ScrolledWindow::new();
    action_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
    action_scroll.set_propagate_natural_height(true);
    action_scroll.set_child(Some(&actions));
    page.append(&action_scroll);
    let status = gtk::Label::new(None);
    status.set_xalign(0.0);
    super::lyrics::stable_notice(&status, "");
    page.append(&status);
    let buffer = editor.view.buffer();
    buffer.set_enable_undo(true);
    let view = gtk::TextView::with_buffer(&buffer);
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.set_left_margin(14);
    view.set_right_margin(14);
    view.set_top_margin(12);
    view.set_bottom_margin(12);
    view.set_editable(editor.view.is_editable());
    view.add_css_class("lyrics-text-editor");
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    scroller.add_css_class("lyrics-text-card");
    scroller.set_child(Some(&view));
    page.append(&scroller);
    let warning = gtk::Label::new(None);
    warning.set_xalign(0.0);
    warning.add_css_class("dim-label");
    super::lyrics::stable_notice(&warning, "");
    page.append(&warning);
    editor.mount_timing_controls(&page);
    tabs.add_titled(&page, Some("timing"), &tr("Timing"));

    // The view and controls follow the original editor's writability, including
    // loading, read-only sources and batch target resets.
    let weak_view = view.downgrade();
    editor.view.connect_editable_notify(move |original| {
        if let Some(view) = weak_view.upgrade() {
            view.set_editable(original.is_editable());
        }
    });
    let update_actions = Rc::new({
        let view = view.downgrade();
        let undo = undo.downgrade();
        let redo = redo.downgrade();
        move || {
            if let (Some(view), Some(undo), Some(redo)) =
                (view.upgrade(), undo.upgrade(), redo.upgrade())
            {
                let buffer = view.buffer();
                undo.set_sensitive(view.is_editable() && buffer.can_undo());
                redo.set_sensitive(view.is_editable() && buffer.can_redo());
            }
        }
    });
    for property in ["can-undo", "can-redo"] {
        let update = update_actions.clone();
        buffer.connect_notify_local(Some(property), move |_, _| update());
    }
    let update = update_actions.clone();
    view.connect_editable_notify(move |_| update());
    update_actions();
    let weak_view = view.downgrade();
    undo.connect_clicked(move |_| {
        if let Some(view) = weak_view.upgrade()
            && view.is_editable() && view.buffer().can_undo()
        {
            view.buffer().undo();
        }
    });
    let weak_view = view.downgrade();
    redo.connect_clicked(move |_| {
        if let Some(view) = weak_view.upgrade()
            && view.is_editable() && view.buffer().can_redo()
        {
            view.buffer().redo();
        }
    });

    // Only examine the draft while this page is selected. No playback clock,
    // extra parser, task, file access, or mutation of the text.
    let refresh = Rc::new({
        let tabs = tabs.downgrade();
        let warning = warning.downgrade();
        let buffer = buffer.downgrade();
        move || {
            let (Some(tabs), Some(warning), Some(buffer)) =
                (tabs.upgrade(), warning.upgrade(), buffer.upgrade())
            else { return };
            if tabs.visible_child_name().as_deref() != Some("timing") {
                return;
            }
            let (start, end) = buffer.bounds();
            let warnings = timing_warnings(&buffer.text(&start, &end, false));
            if warnings == TimingWarnings::default() {
                super::lyrics::stable_notice(&warning, "");
                return;
            }
            super::lyrics::stable_notice(&warning, &tr_with(
                "Duplicate timestamps: {duplicates} · Out of order: {order} · Invalid: {invalid}",
                &[
                    ("duplicates", &warnings.duplicates.to_string()),
                    ("order", &warnings.out_of_order.to_string()),
                    ("invalid", &warnings.invalid.to_string()),
                ],
            ));
        }
    });
    let on_page = refresh.clone();
    tabs.connect_visible_child_name_notify(move |_| on_page());
    buffer.connect_changed(move |_| refresh());
    TimingControls { page, view, mark, play_pause, play_pause_expected: Rc::new(Cell::new(None)), status, subscription: Rc::new(RefCell::new(None)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_lyrics_timing_marks_only_plain_or_single_time_lines() {
        assert_eq!(timed_line("  A", 62_345).as_deref(), Some("  [01:02.345]A"));
        assert_eq!(timed_line("[00:02.00] B", 4_000).as_deref(), Some("[00:04.000] B"));
        for text in ["", "[ar:Test]", "[00:01.00][00:02.00]A", "[00:01.00]<00:01.00>A"] {
            assert!(timed_line(text, 0).is_none());
        }
    }

    #[test]
    fn freequency_lyrics_timing_reports_without_reordering_or_discarding() {
        let text = "[ar:Test]\n[00:02.00]B\n[00:01.00][00:02.00]A\n[01:xx]C\nPlain text";
        assert_eq!(
            timing_warnings(text),
            TimingWarnings { duplicates: 1, out_of_order: 1, invalid: 1 }
        );
        assert_eq!(timing_warnings("[00:00.00]A\n[00:01.00]B"), TimingWarnings::default());
        assert_eq!(timing_warnings("Plain text\n[ar:Test]"), TimingWarnings::default());
    }

    #[test]
    fn freequency_lyrics_timing_bounds_malformed_numeric_tags() {
        let text = "[999999999999999999999999:00]A\n[00:02.00 B";
        assert_eq!(timing_warnings(text).invalid, 2);
    }
}
