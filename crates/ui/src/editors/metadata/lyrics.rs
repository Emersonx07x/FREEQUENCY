use super::{Editor, refresh_save_state};
use adw::prelude::*;
use rufin_core::lyrics::LyricsSearchResult;
use sources::LyricsStorage;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

// Reserve one line regardless of draft contents; the full message remains available.
pub(super) fn stable_notice(label: &gtk::Label, message: &str) {
    label.set_single_line_mode(true);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_text(if message.is_empty() { " " } else { message });
    label.set_tooltip_text((!message.is_empty()).then_some(message));
}

pub(super) struct LyricsPane {
    content: adw::BreakpointBin,
    artist: gtk::Entry,
    title: gtk::Entry,
    status: gtk::Label,
    results: gtk::ListBox,
    storage: gtk::Box,
    embed: gtk::ToggleButton,
    sidecar: gtk::ToggleButton,
    /// Whether the editor holds lyrics to save: the track's own, a picked result's, or typed ones.
    present: Cell<bool>,
    editor: crate::widgets::lyrics_editor::LyricsEditor,
    settings: RefCell<Option<rufin_core::metadata::MetadataLyricsSettings>>,
    bilingual: RefCell<Option<rufin_core::metadata::MetadataBilingualLyrics>>,
    tabs: gtk::Stack,
    switcher: gtk::StackSwitcher,
    translation_page: gtk::StackPage,
    preview_mode: gtk::DropDown,
    timing: super::lyrics_timing::TimingControls,
    translation: crate::widgets::lyrics_editor::LyricsEditor,
    language: gtk::Entry,
    import_original: gtk::Button,
    original_export: super::lyrics_export::ExportControl,
    translation_export: super::lyrics_export::ExportControl,
    import_translation: gtk::Button,
    valid: Cell<bool>,
    dirty: Cell<bool>,
    candidates: RefCell<Vec<LyricsSearchResult>>,
    active: Cell<bool>,
    updating: Cell<bool>,
    sequence: Cell<u64>,
    task: RefCell<Option<gtk::glib::JoinHandle<()>>>,
}

impl Drop for LyricsPane {
    fn drop(&mut self) {
        if let Some(task) = self.task.get_mut().take() {
            task.abort();
        }
    }
}

impl LyricsPane {
    pub(super) fn new(host: &gtk::Box) -> Self {
        let resource = "preferences/dialogs/metadata_lyrics.ui";
        let builder = crate::ui_resource::builder(resource);
        crate::objects!(builder, resource, {
            lyrics_content: adw::BreakpointBin,
            artist: gtk::Entry, title: gtk::Entry, status: gtk::Label,
            results: gtk::ListBox, storage: gtk::Box, embed: gtk::ToggleButton, sidecar: gtk::ToggleButton,
            editor_host: gtk::Box,
        });
        let editor = crate::widgets::lyrics_editor::LyricsEditor::new("", 0, Rc::new(|_| {}));
        let translation = crate::widgets::lyrics_editor::LyricsEditor::new("", 0, Rc::new(|_| {}));
        editor.set_editable(false);
        translation.set_editable(false);
        artist.set_sensitive(false);
        title.set_sensitive(false);
        storage.set_visible(false);
        let tabs = gtk::Stack::new();
        tabs.set_vexpand(true);
        let switcher = gtk::StackSwitcher::new();
        switcher.set_stack(Some(&tabs));
        switcher.set_halign(gtk::Align::Center);
        switcher.set_visible(false);
        let original_page = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let import_original = gtk::Button::with_label(&localization::tr("Import original lyrics"));
        import_original.set_visible(false);
        original_page.append(&import_original);
        let original_export = super::lyrics_export::ExportControl::mount(&original_page);
        original_page.append(&editor.content);
        tabs.add_titled(&original_page, Some("original"), &localization::tr("Original"));
        let timing = super::lyrics_timing::mount(&tabs, &editor);
        let translation_page = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let language = gtk::Entry::new();
        language.set_placeholder_text(Some(&localization::tr("Translation language (e.g. pt)")));
        let import_translation = gtk::Button::with_label(&localization::tr("Import translation"));
        let language_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        language_row.append(&gtk::Label::new(Some(&localization::tr("Language"))));
        language.set_hexpand(true);
        language_row.append(&language);
        translation_page.append(&language_row);
        translation_page.append(&import_translation);
        let translation_export = super::lyrics_export::ExportControl::mount(&translation_page);
        super::lyrics_preview::mount_comparison(&translation_page, &editor, &translation);
        let translation_page = tabs.add_titled(&translation_page, Some("translation"), &localization::tr("Translation"));
        translation_page.set_visible(false);
        let preview_mode = super::lyrics_preview::mount_preview(&tabs, &editor, &translation);
        let tab_scroll = gtk::ScrolledWindow::new();
        tab_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
        tab_scroll.set_propagate_natural_height(true);
        tab_scroll.set_child(Some(&switcher));
        switcher.bind_property("visible", &tab_scroll, "visible").sync_create().build();
        editor_host.append(&tab_scroll);
        super::lyrics_export::mount_format_header(&editor_host, &editor, &translation);
        editor_host.append(&tabs);
        host.append(&lyrics_content);
        Self {
            content: lyrics_content,
            artist,
            title,
            status,
            results,
            storage,
            embed,
            sidecar,
            present: Cell::new(false),
            editor,
            settings: RefCell::new(None),
            bilingual: RefCell::new(None),
            tabs, switcher, translation_page, preview_mode, timing, translation, language, import_original, import_translation, original_export, translation_export,
            valid: Cell::new(true),
            dirty: Cell::new(false),
            candidates: RefCell::new(Vec::new()),
            active: Cell::new(false),
            updating: Cell::new(false),
            sequence: Cell::new(0),
            task: RefCell::new(None),
        }
    }

    pub(super) fn cancel(&self) {
        if let Some(task) = self.task.borrow_mut().take() {
            task.abort();
        }
        self.sequence.set(self.sequence.get().wrapping_add(1));
        if self.settings.borrow().is_none() {
            self.active.set(false);
        }
    }

    pub(super) fn set_busy(&self, busy: bool) {
        self.content.set_sensitive(!busy);
    }

    pub(super) fn refresh_timing(&self, editor: &Editor) {
        self.timing.refresh(editor);
    }

    pub(super) fn reset(&self) {
        self.original_export.reset();
        self.translation_export.reset();
        self.active.set(false);
        self.updating.set(true);
        self.present.set(false);
        self.editor.set_content("", 0);
        self.translation.set_content("", 0);
        self.editor.set_editable(false);
        self.translation.set_editable(false);
        self.artist.set_sensitive(false);
        self.title.set_sensitive(false);
        self.language.set_sensitive(false);
        self.import_original.set_sensitive(false);
        self.import_translation.set_sensitive(false);
        self.storage.set_visible(false);
        self.language.set_text("");
        self.tabs.set_visible_child_name("original");
        self.preview_mode.set_selected(0);
        self.switcher.set_visible(false);
        self.translation_page.set_visible(false);
        self.import_original.set_visible(false);
        self.bilingual.borrow_mut().take();
        self.valid.set(true);
        self.dirty.set(false);
        self.results.remove_all();
        self.status.set_visible(false);
        self.candidates.borrow_mut().clear();
        self.settings.borrow_mut().take();
        self.updating.set(false);
    }

    pub(super) fn valid(&self) -> bool { self.valid.get() }

    fn mode(&self) -> LyricsStorage {
        if self.storage.is_visible() {
            if self.sidecar.is_active() {
                LyricsStorage::Sidecar
            } else {
                LyricsStorage::Embedded
            }
        } else {
            self.settings
                .borrow()
                .as_ref()
                .map_or(LyricsStorage::Server, |settings| settings.storage)
        }
    }

    fn message(&self, message: &str) {
        self.status.set_label(message);
        self.status.set_visible(!message.is_empty());
    }
}

pub(super) fn connect(editor: &Rc<Editor>) {
    editor.lyrics.timing.connect(editor);
    editor.lyrics.original_export.connect(editor, &editor.lyrics.editor, false);
    editor.lyrics.translation_export.connect(editor, &editor.lyrics.translation, true);
    let weak = Rc::downgrade(editor);
    editor
        .pages
        .connect_visible_child_name_notify(move |pages| {
            if pages.visible_child_name().as_deref() == Some("lyrics")
                && let Some(editor) = weak.upgrade()
            {
                activate(&editor);
            }
        });
    for entry in [&editor.lyrics.artist, &editor.lyrics.title] {
        let weak = Rc::downgrade(editor);
        entry.connect_activate(move |_| {
            if let Some(editor) = weak.upgrade() {
                search(&editor, false);
            }
        });
        let weak = Rc::downgrade(editor);
        entry.connect_changed(move |_| {
            if let Some(editor) = weak.upgrade()
                && !editor.lyrics.updating.get()
            {
                search(&editor, true);
            }
        });
        entry.connect_icon_release(|entry, position| {
            if position == gtk::EntryIconPosition::Secondary {
                entry.set_text("");
            }
        });
    }
    for field in [&editor.lyrics.editor, &editor.lyrics.translation] {
        let weak = Rc::downgrade(editor);
        field.view.buffer().connect_changed(move |_| {
            if let Some(editor) = weak.upgrade()
                && !editor.lyrics.updating.get() && buffer_is_writable(&editor)
            {
                // A late import or online result must not overwrite newer manual input.
                editor.lyrics.cancel();
                editor.lyrics.present.set(true);
                stage(&editor);
            }
        });
    }
    let weak = Rc::downgrade(editor);
    editor.lyrics.language.connect_changed(move |_| {
        if let Some(editor) = weak.upgrade()
            && !editor.lyrics.updating.get()
            && editor.lyrics.present.get()
            && buffer_is_writable(&editor)
        {
            // Choosing the language alone is not a request to rewrite an existing
            // original-only lyric. Cancel a pending import if its destination changed.
            editor.lyrics.cancel();
            let has_pair = editor.lyrics.bilingual.borrow().as_ref()
                .is_some_and(|pair| pair.has_local_translation);
            if has_pair || !buffer_text(&editor.lyrics.translation).trim().is_empty() {
                stage(&editor);
            }
        }
    });
    for (button, translated) in [(&editor.lyrics.import_original, false), (&editor.lyrics.import_translation, true)] {
        let weak = Rc::downgrade(editor);
        button.connect_clicked(move |_| {
            if let Some(editor) = weak.upgrade() {
                import(&editor, translated);
            }
        });
    }
    for button in [&editor.lyrics.embed, &editor.lyrics.sidecar] {
        let weak = Rc::downgrade(editor);
        button.connect_toggled(move |button| {
            if button.is_active()
                && let Some(editor) = weak.upgrade()
                && !editor.lyrics.updating.get()
                && editor.lyrics.present.get()
            {
                stage(&editor);
            }
        });
    }
    let weak = Rc::downgrade(editor);
    editor.lyrics.results.connect_row_selected(move |_, row| {
        let Some(editor) = weak.upgrade() else { return };
        let candidate = row.and_then(|row| {
            editor
                .lyrics
                .candidates
                .borrow()
                .get(row.index() as usize)
                .cloned()
        });
        let Some(candidate) = candidate else { return };
        if !candidate.content.can_save() {
            return;
        }
        editor.lyrics.cancel();
        let sequence = editor.lyrics.sequence.get();
        let model = editor.model();
        let original_only = editor.lyrics.bilingual.borrow().is_some();
        let weak = Rc::downgrade(&editor);
        let task = gtk::glib::spawn_future_local(async move {
            let result = if original_only {
                model.resolve_original_lyrics(candidate).await
            } else {
                model.resolve_lyrics(candidate).await
            };
            let Some(editor) = weak.upgrade() else { return };
            if sequence != editor.lyrics.sequence.get() {
                return;
            }
            match result {
                Ok(Some(text)) => {
                    editor.lyrics.updating.set(true);
                    editor.lyrics.editor.set_content(&text, 0);
                    editor.lyrics.updating.set(false);
                    let writable = editor
                        .lyrics
                        .settings
                        .borrow()
                        .as_ref()
                        .is_some_and(|settings| !settings.storages.is_empty());
                    editor.lyrics.editor.set_editable(writable);
                    editor.lyrics.present.set(true);
                    if writable {
                        stage(&editor);
                    }
                }
                Ok(None) => editor.lyrics.message(&localization::tr("No lyrics")),
                Err(error) => editor.lyrics.message(&error.to_string()),
            }
        });
        editor.lyrics.task.replace(Some(task));
    });
}

pub(super) fn activate(editor: &Rc<Editor>) {
    if editor.lyrics.active.replace(true) {
        return;
    }
    let model = editor.model();
    let weak = Rc::downgrade(editor);
    let sequence = editor.lyrics.sequence.get();
    let task = gtk::glib::spawn_future_local(async move {
        let result = async {
            let settings = model.lyrics_settings().await?;
            let bilingual = model.bilingual_lyrics_settings().await?;
            Ok::<_, sources::SourceMetadataError>((settings, bilingual))
        }.await;
        let Some(editor) = weak.upgrade() else { return };
        if sequence != editor.lyrics.sequence.get() {
            return;
        }
        match result {
            Ok((settings, bilingual)) => {
                editor.lyrics.updating.set(true);
                editor.lyrics.artist.set_text(&settings.artist);
                editor.lyrics.title.set_text(&settings.title);
                editor
                    .lyrics
                    .storage
                    .set_visible(settings.storages.len() > 1);
                editor
                    .lyrics
                    .sidecar
                    .set_active(settings.storage == LyricsStorage::Sidecar);
                editor
                    .lyrics
                    .embed
                    .set_active(settings.storage == LyricsStorage::Embedded);
                editor.lyrics.artist.set_sensitive(settings.can_search);
                editor.lyrics.title.set_sensitive(settings.can_search);
                editor
                    .lyrics
                    .editor
                    .set_editable(!settings.storages.is_empty());
                let supported = bilingual.is_some();
                let mut local = false;
                if let Some(pair) = &bilingual {
                    editor.lyrics.editor.set_content(settings.text.as_deref().unwrap_or(&pair.original), 0);
                    editor.lyrics.translation.set_content(&pair.translation, 0);
                    editor.lyrics.language.set_text(&pair.language);
                    local = !pair.original.trim().is_empty() || pair.has_local_translation;
                    editor.lyrics.present.set(local || settings.text.is_some());
                    editor.lyrics.dirty.set(settings.text.is_some());
                    if pair.has_local_translation {
                        editor.lyrics.embed.set_sensitive(pair.embedded_available);
                        if !pair.embedded_available {
                            editor.lyrics.sidecar.set_active(true);
                            editor.lyrics.message(&localization::tr("Bilingual lyrics will be saved in a separate file; embedding is unavailable for this track."));
                        } else if pair.embedded_present && settings.text.is_none() {
                            editor.lyrics.embed.set_active(true);
                        }
                    }
                } else if let Some(text) = &settings.text {
                    editor.lyrics.editor.set_content(text, 0);
                    editor.lyrics.present.set(true);
                }
                editor.lyrics.translation_page.set_visible(supported);
                editor.lyrics.switcher.set_visible(true);
                editor.lyrics.import_original.set_visible(supported);
                editor.lyrics.translation.set_editable(supported && !settings.storages.is_empty());
                editor.lyrics.import_original.set_sensitive(supported && !settings.storages.is_empty());
                editor.lyrics.import_translation.set_sensitive(supported && !settings.storages.is_empty());
                editor.lyrics.language.set_sensitive(supported && !settings.storages.is_empty());
                let can_search = settings.can_search;
                editor.lyrics.bilingual.replace(bilingual);
                editor.lyrics.settings.replace(Some(settings));
                editor.lyrics.updating.set(false);
                if editor.lyrics.dirty.get() {
                    stage(&editor);
                }
                if can_search && !local && !editor.lyrics.dirty.get() {
                    search(&editor, false);
                }
            }
            Err(error) => {
                editor.lyrics.active.set(false);
                editor.lyrics.editor.set_editable(false);
                editor.lyrics.message(&error.to_string());
            }
        }
    });
    editor.lyrics.task.replace(Some(task));
}

fn search(editor: &Rc<Editor>, delayed: bool) {
    if !editor
        .lyrics
        .settings
        .borrow()
        .as_ref()
        .is_some_and(|settings| settings.can_search)
    {
        return;
    }
    editor.lyrics.cancel();
    let sequence = editor.lyrics.sequence.get();
    let artist = editor.lyrics.artist.text().trim().to_string();
    let title = editor.lyrics.title.text().trim().to_string();
    editor.lyrics.results.remove_all();
    editor.lyrics.candidates.borrow_mut().clear();
    if artist.is_empty() && title.is_empty() {
        editor.lyrics.message(&localization::tr("Type to search"));
        return;
    }
    editor.lyrics.message(&localization::tr("Searching..."));
    let model = editor.model();
    let weak = Rc::downgrade(editor);
    let task = gtk::glib::spawn_future_local(async move {
        if delayed {
            gtk::glib::timeout_future(std::time::Duration::from_millis(600)).await;
        }
        let result = model.search_lyrics(artist, title).await;
        let Some(editor) = weak.upgrade() else { return };
        if sequence != editor.lyrics.sequence.get() {
            return;
        }
        editor.lyrics.results.remove_all();
        match result {
            Ok(results) => {
                for result in &results {
                    let row = adw::ActionRow::builder()
                        .title(crate::widgets::lyrics_editor::lyrics_result_title_markup(
                            result,
                        ))
                        .subtitle(
                            crate::widgets::lyrics_editor::lyrics_result_subtitle_markup(result),
                        )
                        .build();
                    row.set_activatable(true);
                    row.set_selectable(result.content.can_save());
                    editor.lyrics.results.append(&row);
                }
                let message = if results.is_empty() {
                    localization::tr("No results")
                } else {
                    String::new()
                };
                editor.lyrics.message(&message);
                editor.lyrics.candidates.replace(results);
            }
            Err(error) => editor.lyrics.message(&error.to_string()),
        }
    });
    editor.lyrics.task.replace(Some(task));
}

fn buffer_text(field: &crate::widgets::lyrics_editor::LyricsEditor) -> String {
    let buffer = field.view.buffer();
    let (start, end) = buffer.bounds();
    buffer.text(&start, &end, false).to_string()
}

fn stage(editor: &Editor) {
    let pane = &editor.lyrics;
    pane.dirty.set(true);
    let original = buffer_text(&pane.editor);
    let translation = buffer_text(&pane.translation);
    let settings = pane.bilingual.borrow();
    let paired = settings.as_ref().is_some_and(|pair| pair.has_local_translation || !translation.trim().is_empty());
    let can_embed_pair = settings.as_ref().is_some_and(|pair| pair.embedded_available);
    pane.updating.set(true);
    pane.embed.set_sensitive(!paired || can_embed_pair);
    if paired && !can_embed_pair {
        pane.sidecar.set_active(true);
    }
    pane.updating.set(false);
    let result = if let Some(settings) = settings.as_ref().filter(|_| paired) {
        let storage = if can_embed_pair && pane.mode() == LyricsStorage::Embedded {
            LyricsStorage::Embedded
        } else {
            LyricsStorage::Sidecar
        };
        editor.model().set_bilingual_lyrics(original, translation, pane.language.text().to_string(), storage, settings)
    } else {
        editor.model().set_lyrics(original, pane.mode());
        Ok(())
    };
    pane.valid.set(result.is_ok());
    match result {
        Ok(()) if paired && !can_embed_pair => pane.message(&localization::tr("Bilingual lyrics will be saved in a separate file; embedding is unavailable for this track.")),
        Ok(()) => pane.message(""),
        Err(error) => pane.message(&error.to_string()),
    }
    refresh_save_state(editor);
}

fn import(editor: &Rc<Editor>, translated: bool) {
    let pane = &editor.lyrics;
    if pane.bilingual.borrow().is_none() || !buffer_is_writable(editor) {
        return;
    }
    pane.cancel();
    let sequence = pane.sequence.get();
    let model = editor.model();
    let parent = pane.import_original.root().and_downcast::<gtk::Window>();
    let chooser = gtk::FileDialog::builder().title(localization::tr("Import lyrics from file")).build();
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("TXT / LRC"));
    for pattern in ["*.txt", "*.TXT", "*.lrc", "*.LRC"] {
        filter.add_pattern(pattern);
    }
    let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    chooser.set_filters(Some(&filters));
    chooser.set_default_filter(Some(&filter));
    let weak = Rc::downgrade(editor);
    let task = gtk::glib::spawn_future_local(async move {
        let result = match chooser.open_future(parent.as_ref()).await {
            Ok(file) => match file.path() {
                Some(path) => model.import_local_lyrics_text(path).await,
                None => Err(sources::SourceMetadataError::Unavailable),
            },
            Err(error) if error.matches(gtk::DialogError::Dismissed) || error.matches(gtk::DialogError::Cancelled) => return,
            Err(error) => Err(sources::SourceMetadataError::Write(error.to_string())),
        };
        let Some(editor) = weak.upgrade() else { return };
        if editor.lyrics.sequence.get() != sequence { return; }
        match result {
            Ok(text) => {
                editor.lyrics.updating.set(true);
                let field = if translated { &editor.lyrics.translation } else { &editor.lyrics.editor };
                field.set_content(&text, 0);
                editor.lyrics.updating.set(false);
                editor.lyrics.present.set(true);
                stage(&editor);
            }
            Err(error) => editor.lyrics.message(&error.to_string()),
        }
    });
    pane.task.replace(Some(task));
}

pub(super) fn commit(editor: &Editor) {
    // Existing local lyrics are not a draft until the user edits or imports them.
    if editor.lyrics.dirty.get() && buffer_is_writable(editor) {
        editor.lyrics.editor.text();
        editor.lyrics.translation.text();
        stage(editor);
    }
}

fn buffer_is_writable(editor: &Editor) -> bool {
    editor
        .lyrics
        .settings
        .borrow()
        .as_ref()
        .is_some_and(|settings| !settings.storages.is_empty())
}
