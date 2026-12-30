//! Local comparison and preview, sharing the existing pair of editable drafts.
use adw::prelude::*;
use localization::tr;
use rufin_core::metadata::{LyricsDraftPreviewError, lyrics_draft_preview};
use std::rc::Rc;
use crate::widgets::lyrics_editor::LyricsEditor;

fn text_view(buffer: &gtk::TextBuffer, label: &str) -> gtk::TextView {
    let view = gtk::TextView::with_buffer(buffer);
    view.set_editable(false);
    view.set_cursor_visible(false);
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.set_left_margin(14);
    view.set_right_margin(14);
    view.set_top_margin(12);
    view.set_bottom_margin(12);
    view.add_css_class("lyrics-text-editor");
    view.update_property(&[gtk::accessible::Property::Label(label)]);
    view
}

fn scroll(view: &gtk::TextView) -> gtk::ScrolledWindow {
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    scroller.set_hexpand(true);
    scroller.set_min_content_height(100);
    scroller.add_css_class("lyrics-text-card");
    scroller.set_child(Some(view));
    scroller
}

pub(super) fn mount_comparison(
    page: &gtk::Box,
    original: &LyricsEditor,
    translation: &LyricsEditor,
) {
    let columns = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    columns.set_homogeneous(true);
    let original_column = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let original_title = gtk::Label::new(Some(&tr("Original")));
    original_title.add_css_class("heading");
    original_column.append(&original_title);
    // The original is a selectable read-only view of precisely the same buffer.
    // Edits stay in the Original tab; translation never changes that buffer.
    let reference = text_view(&original.view.buffer(), &tr("Original"));
    original_column.append(&scroll(&reference));
    columns.append(&original_column);

    let translation_column = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let translation_title = gtk::Label::new(Some(&tr("Translation")));
    translation_title.add_css_class("heading");
    translation_column.append(&translation_title);
    translation_column.append(&translation.content);
    columns.append(&translation_column);

    let responsive = adw::BreakpointBin::new();
    responsive.set_width_request(240);
    responsive.set_height_request(240);
    responsive.set_vexpand(true);
    responsive.set_child(Some(&columns));
    let narrow = adw::Breakpoint::new(
        adw::BreakpointCondition::parse("max-width: 440sp").expect("lyrics comparison breakpoint"),
    );
    narrow.add_setter(&columns, "orientation", Some(&gtk::Orientation::Vertical.to_value()));
    responsive.add_breakpoint(narrow);
    page.append(&responsive);
}

fn text(buffer: &gtk::TextBuffer) -> String {
    let (start, end) = buffer.bounds();
    buffer.text(&start, &end, false).to_string()
}

pub(super) fn mount_preview(
    tabs: &gtk::Stack, original: &LyricsEditor, translation: &LyricsEditor,
) -> gtk::DropDown {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let mode_labels = [tr("Original"), tr("Translation"), tr("Bilingual")];
    let choices = mode_labels.iter().map(String::as_str).collect::<Vec<_>>();
    let mode = gtk::DropDown::from_strings(&choices);
    mode.set_halign(gtk::Align::Center);
    mode.update_property(&[gtk::accessible::Property::Label(&tr("Preview"))]);
    page.append(&mode);
    let status = gtk::Label::new(None);
    status.set_wrap(true);
    status.set_xalign(0.0);
    status.add_css_class("dim-label");
    status.set_visible(false);
    page.append(&status);
    let output = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
    output.create_tag(Some("translation"), &[("scale", &0.85_f64)]);
    let preview = text_view(&output, &tr("Preview"));
    preview.set_justification(gtk::Justification::Center);
    page.append(&scroll(&preview));
    tabs.add_titled(&page, Some("preview"), &tr("Preview"));

    // All signal handlers keep weak references. No parsing or rendering occurs
    // while this page is hidden, and preview cannot write to either draft.
    let refresh = Rc::new({
        let tabs = tabs.downgrade();
        let mode = mode.downgrade();
        let status = status.downgrade();
        let output = output.downgrade();
        let original = original.view.buffer().downgrade();
        let translation = translation.view.buffer().downgrade();
        move || {
            let (Some(tabs), Some(mode), Some(status), Some(output), Some(original), Some(translation)) =
                (tabs.upgrade(), mode.upgrade(), status.upgrade(), output.upgrade(), original.upgrade(), translation.upgrade())
            else { return };
            if tabs.visible_child_name().as_deref() != Some("preview") {
                output.set_text("");
                return;
            }
            let content = lyrics_draft_preview(&text(&original), &text(&translation));
            output.set_text("");
            let mut message = String::new();
            let has_original = content.original.iter().any(|line| !line.trim().is_empty());
            let has_translation = content.translated.iter().any(|line| !line.trim().is_empty());
            let error_text = |error| match error {
                LyricsDraftPreviewError::Large => tr("Lyrics are too large to preview here."),
                LyricsDraftPreviewError::Invalid => tr("Lyrics could not be previewed."),
            };
            match mode.selected() {
                1 if has_translation => output.set_text(&content.translated.join("\n")),
                2 if has_translation && has_original => {
                    let mut end = output.end_iter();
                    for (line, translated) in content.paired {
                        output.insert(&mut end, &line);
                        output.insert(&mut end, "\n");
                        if let Some(translated) = translated.filter(|translated| translated.trim() != line.trim()) {
                            output.insert_with_tags_by_name(&mut end, &translated, &["translation"]);
                            output.insert(&mut end, "\n");
                        }
                        output.insert(&mut end, "\n");
                    }
                    if content.unpaired_translation {
                        message = tr("Unpaired lines are available in Translation mode.");
                    }
                }
                2 if has_translation => {
                    output.set_text(&content.translated.join("\n"));
                    message = tr("Original unavailable; showing translation.");
                }
                selection => {
                    output.set_text(&content.original.join("\n"));
                    if let Some(error) = content.original_error {
                        message = error_text(error);
                    } else if selection != 0 {
                        message = tr("Translation unavailable; showing original.");
                        if let Some(error) = content.translation_error {
                            message.push(' ');
                            message.push_str(&error_text(error));
                        }
                    }
                }
            }
            if output.char_count() == 0 && message.is_empty() {
                message = if content.instrumental { tr("Instrumental") } else { tr("No lyrics") };
            }
            status.set_text(&message);
            status.set_visible(!message.is_empty());
        }
    });
    let on_page = refresh.clone();
    tabs.connect_visible_child_name_notify(move |_| on_page());
    let on_mode = refresh.clone();
    mode.connect_selected_notify(move |_| on_mode());
    for buffer in [original.view.buffer(), translation.view.buffer()] {
        let refresh = refresh.clone();
        buffer.connect_changed(move |_| refresh());
    }
    mode
}
