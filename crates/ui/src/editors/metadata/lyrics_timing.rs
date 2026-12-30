//! Timing edits operate on the same draft as Original, not the playing track.
use adw::prelude::*;
use localization::{tr, tr_with};
use std::{collections::HashSet, rc::Rc};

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

pub(super) fn mount(tabs: &gtk::Stack, editor: &crate::widgets::lyrics_editor::LyricsEditor) {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let undo = gtk::Button::with_label(&tr("Undo"));
    let redo = gtk::Button::with_label(&tr("Redo"));
    actions.append(&undo);
    actions.append(&redo);
    page.append(&actions);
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
    warning.set_wrap(true);
    warning.set_xalign(0.0);
    warning.add_css_class("dim-label");
    warning.set_visible(false);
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
            warning.set_visible(warnings != TimingWarnings::default());
            warning.set_text(&tr_with(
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
