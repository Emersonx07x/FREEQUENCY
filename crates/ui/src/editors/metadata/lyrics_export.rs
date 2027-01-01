//! Export an explicitly selected draft without publishing editor changes.
use super::Editor;
use adw::prelude::*;
use localization::{tr, tr_with};
use rufin_core::lyrics::lyrics_text_format;
use std::{cell::{Cell, RefCell}, rc::Rc, sync::Arc};

fn text(buffer: &gtk::TextBuffer) -> String {
    let (start, end) = buffer.bounds();
    buffer.text(&start, &end, false).to_string()
}

pub(super) fn mount_format_header(
    host: &gtk::Box,
    original: &crate::widgets::lyrics_editor::LyricsEditor,
    translation: &crate::widgets::lyrics_editor::LyricsEditor,
) {
    let label = gtk::Label::new(None);
    label.set_xalign(0.0);
    super::lyrics::stable_notice(&label, "");
    label.add_css_class("dim-label");
    host.append(&label);
    let refresh = Rc::new({
        let label = label.downgrade();
        let original = original.view.buffer().downgrade();
        let translation = translation.view.buffer().downgrade();
        move || {
            let (Some(label), Some(original), Some(translation)) =
                (label.upgrade(), original.upgrade(), translation.upgrade())
            else { return };
            if !label.is_mapped() {
                return;
            }
            let original = lyrics_text_format(&text(&original)).extension();
            let translated = lyrics_text_format(&text(&translation)).extension();
            let mut formats = Vec::new();
            for (name, format) in [(tr("Original"), original), (tr("Translation"), translated)] {
                if let Some(format) = format {
                    formats.push(format!("{name}: {}", format.to_ascii_uppercase()));
                }
            }
            super::lyrics::stable_notice(&label, &formats.join(" · "));
        }
    });
    let on_map = refresh.clone();
    label.connect_map(move |_| on_map());
    for buffer in [original.view.buffer(), translation.view.buffer()] {
        let refresh = refresh.clone();
        buffer.connect_changed(move |_| refresh());
    }
}

pub(super) struct ExportControl {
    button: gtk::Button,
    status: gtk::Label,
    pending: Rc<Cell<bool>>,
    task: Rc<RefCell<Option<gtk::glib::JoinHandle<()>>>>,
}

impl ExportControl {
    pub(super) fn mount(page: &gtk::Box) -> Self {
        let button = gtk::Button::with_label(&tr("Export"));
        button.set_sensitive(false);
        button.set_tooltip_text(Some(&tr("Export the unsaved draft to a new file; existing files are not overwritten.")));
        page.append(&button);
        let status = gtk::Label::new(None);
        status.set_xalign(0.0);
        super::lyrics::stable_notice(&status, "");
        page.append(&status);
        Self { button, status, pending: Rc::new(Cell::new(false)), task: Rc::new(RefCell::new(None)) }
    }

    pub(super) fn reset(&self) {
        if let Some(task) = self.task.borrow_mut().take() {
            task.abort();
        }
        self.pending.set(false);
        super::lyrics::stable_notice(&self.status, "");
        self.button.set_sensitive(false);
    }

    pub(super) fn connect(
        &self,
        editor: &Rc<Editor>,
        field: &crate::widgets::lyrics_editor::LyricsEditor,
        translated: bool,
    ) {
        let refresh = Rc::new({
            let pending = self.pending.clone();
            let button = self.button.downgrade();
            let view = field.view.downgrade();
            move || {
                if let (Some(button), Some(view)) = (button.upgrade(), view.upgrade()) {
                    button.set_sensitive(view.is_editable() && !pending.get() && view.buffer().char_count() > 0);
                }
            }
        });
        let update = refresh.clone();
        field.view.connect_editable_notify(move |_| update());
        let update = refresh.clone();
        let status = self.status.downgrade();
        field.view.buffer().connect_changed(move |_| {
            if let Some(status) = status.upgrade() {
                super::lyrics::stable_notice(&status, "");
            }
            update();
        });
        refresh();
        let weak = Rc::downgrade(editor);
        let view = field.view.downgrade();
        let status = self.status.downgrade();
        let pending = self.pending.clone();
        let task = self.task.clone();
        self.button.connect_clicked(move |button| {
            let (Some(editor), Some(view), Some(status)) = (weak.upgrade(), view.upgrade(), status.upgrade())
            else { return };
            if editor.busy.get() || !view.is_editable() || !view.is_sensitive() || pending.get() {
                return;
            }
            let draft = text(&view.buffer());
            let Some(extension) = lyrics_text_format(&draft).extension() else {
                return;
            };
            let model = editor.model();
            if model.selected_track_uri().is_err() {
                return;
            }
            let name = if translated { "translation" } else { "lyrics" };
            let chooser = gtk::FileDialog::builder()
                .title(tr("Export"))
                .initial_name(format!("{name}.{extension}"))
                .build();
            let filter = gtk::FileFilter::new();
            filter.set_name(Some(&extension.to_ascii_uppercase()));
            filter.add_pattern(&format!("*.{extension}"));
            filter.add_pattern(&format!("*.{}", extension.to_ascii_uppercase()));
            let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);
            chooser.set_filters(Some(&filters));
            chooser.set_default_filter(Some(&filter));
            let parent = button.root().and_downcast::<gtk::Window>();
            pending.set(true);
            refresh();
            super::lyrics::stable_notice(&status, "");
            let weak = Rc::downgrade(&editor);
            let view = view.downgrade();
            let status = status.downgrade();
            let pending = pending.clone();
            let refresh = refresh.clone();
            let runtime = editor.runtime.clone();
            let handle = gtk::glib::spawn_future_local(async move {
                let selected = chooser.save_future(parent.as_ref()).await;
                let result = match selected {
                    Ok(file) => {
                        let (Some(editor), Some(view)) = (weak.upgrade(), view.upgrade()) else { return };
                        // A chooser may outlive a target change, reset or newer edit.
                        if !Arc::ptr_eq(&editor.model(), &model) || editor.busy.get()
                            || !view.is_editable() || text(&view.buffer()) != draft
                        {
                            Err(tr("The lyrics draft changed. Export it again."))
                        } else if let Some(path) = file.path() {
                            if !path.extension().and_then(|value| value.to_str())
                                .is_some_and(|value| value.eq_ignore_ascii_case(extension))
                            {
                                Err(tr_with("Use the .{format} filename extension.", &[("format", extension)]))
                            } else {
                                drop(editor);
                                match runtime.spawn_blocking(move || rufin_core::metadata::export_lyrics_draft(&path, &draft)).await {
                                    Ok(Ok(())) => Ok(()),
                                    Ok(Err(error)) if error.kind() == std::io::ErrorKind::AlreadyExists =>
                                        Err(tr("Choose a new filename; the destination already exists.")),
                                    Ok(Err(error)) => Err(error.to_string()),
                                    Err(error) => Err(error.to_string()),
                                }
                            }
                        } else {
                            Err(tr("Choose a local file."))
                        }
                    }
                    Err(error) if error.matches(gtk::DialogError::Dismissed) || error.matches(gtk::DialogError::Cancelled) => {
                        pending.set(false);
                        refresh();
                        return;
                    }
                    Err(error) => Err(error.to_string()),
                };
                pending.set(false);
                refresh();
                if weak.upgrade().is_some_and(|editor| Arc::ptr_eq(&editor.model(), &model))
                    && let Some(status) = status.upgrade()
                {
                    super::lyrics::stable_notice(&status, &result.err().unwrap_or_else(|| tr("Lyrics exported")));
                }
            });
            task.replace(Some(handle));
        });
    }
}

impl Drop for ExportControl {
    fn drop(&mut self) {
        self.reset();
    }
}
