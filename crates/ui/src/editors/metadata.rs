use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use localization::{msgid, tr, tr_with};

use crate::shell::shell::Shell;
use crate::widgets::field_layout::compact_field_row_group;
use crate::widgets::layout::large_popup_content_width;
use rufin_core::metadata::MetadataItemId;
use sources::SourceMetadataError;
use std::sync::Arc;

const EDITOR_WIDTH: i32 = 850;

use rufin_core::metadata::{MetadataEditor, mixed_field_label};

mod artwork;
mod batch;
mod close;
mod file;
mod identity;
mod kinds;
mod lookup;
mod lyrics;
mod lyrics_export;
mod lyrics_timing;
mod lyrics_preview;
mod navigation;
use batch::build_batch_dialog;

struct MetadataEntry {
    field: String,
    group: adw::PreferencesGroup,
    row: adw::PreferencesRow,
    control: kinds::Control,
    undo: gtk::Button,
    clear: gtk::Button,
}

struct Editor {
    entries: Vec<MetadataEntry>,
    locked: Option<adw::SwitchRow>,
    model: RefCell<Arc<MetadataEditor>>,
    status: gtk::Label,
    save_state: gtk::Label,
    lookup: gtk::Button,
    runtime: tokio::runtime::Handle,
    playback: Arc<rufin_core::playback::PlaybackOwner>,
    on_change: Option<Rc<dyn Fn()>>,
    save: gtk::Button,
    cancel: gtk::Button,
    busy: Cell<bool>,
    finished_commit: Cell<bool>,
    updating: Cell<bool>,
    scope_controls: Option<gtk::Widget>,
    artwork: artwork::ArtworkEditor,
    lyrics: lyrics::LyricsPane,
    pages: gtk::Stack,
    page_switcher_host: gtk::ScrolledWindow,
    detail_page: gtk::StackPage,
    catalog_page: gtk::StackPage,
    file_page: gtk::StackPage,
    file: file::FilePane,
    identity: identity::TargetHeader,
    artwork_page: gtk::StackPage,
    lyrics_page: gtk::StackPage,
    lookup_actions: gtk::Box,
    scope_label: gtk::Label,
    scope_spacer: gtk::Box,
    lock_group: adw::PreferencesGroup,
}

struct MetadataView {
    content: gtk::Widget,
    editor: Rc<Editor>,
}

#[derive(Clone, Copy)]
enum InitialPage {
    General,
    Artwork,
    Lyrics,
}

fn show_initial_page(editor: &Rc<Editor>, page: InitialPage) {
    match page {
        InitialPage::General => {}
        InitialPage::Artwork => artwork::show_artwork_page(editor),
        InitialPage::Lyrics if editor.model().selected_track_uri().is_ok() => {
            editor.pages.set_visible_child(&editor.lyrics_page.child());
            lyrics::activate(editor);
        }
        InitialPage::Lyrics => {}
    }
}

fn build_dialog(
    model: Arc<MetadataEditor>,
    runtime: tokio::runtime::Handle,
    initial_page: InitialPage,
    playback: Arc<rufin_core::playback::PlaybackOwner>,
    initial_file: Option<gtk::gio::File>,
) -> adw::Dialog {
    let (dialog, view) = build_editor_view(model, None, None, None, runtime, playback);
    show_initial_page(&view.editor, initial_page);
    if let Some(file) = initial_file {
        artwork::import_file(&view.editor, file);
    }
    dialog.set_child(Some(&view.content));
    let weak = Rc::downgrade(&view.editor);
    close::install(&dialog, move || {
        weak.upgrade().map_or(close::Decision::Close, |editor| editor.close_decision())
    });
    let owner = RefCell::new(Some(view));
    dialog.connect_closed(move |_| {
        owner.borrow_mut().take();
    });
    dialog
}

fn build_editor_view(
    model: Arc<MetadataEditor>,
    outer: Option<&adw::Dialog>,
    scope_controls: Option<&gtk::Widget>,
    on_change: Option<Rc<dyn Fn()>>,
    runtime: tokio::runtime::Handle,
    playback: Arc<rufin_core::playback::PlaybackOwner>,
) -> (adw::Dialog, MetadataView) {
    let resource = "preferences/dialogs/metadata.ui";
    let builder = crate::ui_resource::builder(resource);
    crate::objects!(builder, resource, {
        editor_dialog: adw::Dialog,
        editor_toolbar: adw::ToolbarView,
        editor_header: adw::HeaderBar,
        editor_pages: gtk::Stack,
        page_switcher_host: gtk::ScrolledWindow,
        fields: gtk::Box,
        detail_fields: gtk::Box,
        catalog_fields: gtk::Box,
        file_host: gtk::Box,
        target_header: gtk::Box,
        artwork_host: gtk::Box,
        lyrics_host: gtk::Box,
        lookup_actions: gtk::Box,
        scope_label: gtk::Label,
        scope_spacer: gtk::Box,
        lookup: gtk::Button,
        lookup_content: adw::ButtonContent,
        musicbrainz_lookup_label: gtk::Label,
        status: gtk::Label,
        save_state: gtk::Label,
        cancel: gtk::Button,
        save: gtk::Button,
    });
    if model.draft.kind != sources::SourceEntityKind::Track && model.track_batch().is_none() {
        lookup_content.set_label(&musicbrainz_lookup_label.label());
    }
    editor_header.set_visible(outer.is_none());
    crate::widgets::controls::configure_dialog_header(&editor_header);
    let width = large_popup_content_width(EDITOR_WIDTH);
    editor_dialog.set_content_width(width);
    editor_dialog.set_child(None::<&gtk::Widget>);
    let content = crate::widgets::layout::preferred_width_owner(&editor_toolbar, width)
        .upcast::<gtk::Widget>();
    let dialog = editor_dialog.downgrade();
    editor_pages.connect_visible_child_name_notify(move |pages| {
        if let Some(dialog) = dialog.upgrade() {
            dialog
                .set_follows_content_size(pages.visible_child_name().as_deref() == Some("artwork"));
        }
    });
    let external_lookup_allowed = model.snapshot().external_lookup_allowed;
    lookup.set_sensitive(external_lookup_allowed);
    let mut entries = Vec::new();
    let mut locked = None;
    append_draft_fields(&model, &mut entries, &mut locked);
    for row in &entries {
        let host = match field_page(&row.field) {
            FieldPage::General => &fields,
            FieldPage::Details => &detail_fields,
            FieldPage::Catalog => &catalog_fields,
        };
        host.append(&row.group);
    }
    let lock_group = compact_field_row_group(locked.as_ref().unwrap());
    fields.append(&lock_group);
    let detail_page = editor_pages.page(&detail_fields);
    let catalog_page = editor_pages.page(&catalog_fields);
    let file_page = editor_pages.page(&file_host);
    let file = file::FilePane::new(file_host);
    let artwork_page = editor_pages.page(&artwork_host);
    let lyrics_page = editor_pages.page(&lyrics_host);
    editor_pages.set_transition_type(gtk::StackTransitionType::Crossfade);
    editor_pages.set_transition_duration(160);
    let artwork = artwork::ArtworkEditor::new(&artwork_host, external_lookup_allowed);

    let lyrics = lyrics::LyricsPane::new(&lyrics_host);
    let editor = Rc::new(Editor {
        entries,
        locked,
        model: RefCell::new(model),
        pages: editor_pages,
        page_switcher_host,
        detail_page,
        catalog_page,
        file_page,
        file,
        identity: identity::TargetHeader::new(&target_header),
        artwork_page,
        lyrics_page,
        lookup_actions,
        scope_label,
        scope_spacer,
        lock_group,
        status,
        save_state,
        lookup,
        runtime,
        playback,
        on_change,
        save,
        cancel,
        busy: Cell::new(false),
        finished_commit: Cell::new(false),
        updating: Cell::new(false),
        scope_controls: scope_controls.cloned(),
        artwork,
        lyrics,
    });
    editor.lookup.set_visible(outer.is_none());
    connect_editor_changes(&editor);
    connect_suggestions(&editor);
    refresh_editor_fields(&editor);
    refresh_save_state(&editor);
    let close = outer.unwrap_or(&editor_dialog).downgrade();
    editor.cancel.connect_clicked(move |_| {
        if let Some(dialog) = close.upgrade() {
            dialog.close();
        }
    });
    let parent = outer.unwrap_or(&editor_dialog).downgrade();
    let weak = Rc::downgrade(&editor);
    editor.lookup.connect_clicked(move |_| {
        let Some(editor) = weak.upgrade() else { return };
        if !editor.can_leave_draft() {
            return;
        }
        lyrics::commit(&editor);
        if !editor.can_leave_draft() {
            return;
        }
        artwork::cancel(&editor);
        editor.lyrics.cancel();
        let model = editor.model();
        let parent = parent.clone();
        let weak = Rc::downgrade(&editor);
        editor.set_busy(true, &tr("Save"));
        gtk::glib::spawn_future_local(async move {
            let review = rufin_core::metadata::MetadataLookupReview::open(model).await;
            let Some(editor) = weak.upgrade() else { return };
            editor.set_busy(false, &tr("Save"));
            match review {
                Ok(review) => {
                    if let Some(parent) = parent.upgrade() {
                        let weak = Rc::downgrade(&editor);
                        lookup::present(
                            &parent,
                            review,
                            editor.runtime.clone(),
                            Rc::new(move |accepted| {
                                if accepted && let Some(editor) = weak.upgrade() {
                                    refresh_editor_fields(&editor);
                                    refresh_save_state(&editor);
                                    editor.changed();
                                }
                            }),
                        );
                    }
                }
                Err(error) => editor.show_error(&error.to_string()),
            }
        });
    });
    identity::refresh(&editor);
    artwork::connect(&editor);
    lyrics::connect(&editor);
    file::connect(&editor);
    connect_save(outer.unwrap_or(&editor_dialog), &editor);
    (editor_dialog, MetadataView { content, editor })
}

/// A field holding the library's artists, albums, genres or moods suggests them as it is typed.
fn connect_suggestions(editor: &Rc<Editor>) {
    let fields = editor.model().snapshot().fields;
    for entry in &editor.entries {
        if !fields
            .iter()
            .any(|presented| presented.suggests && presented.field.key == entry.field)
        {
            continue;
        }
        let (weak, key) = (Rc::downgrade(editor), entry.field.clone());
        entry.control.attach_suggestions(move |text, show| {
            let Some(editor) = weak.upgrade() else { return };
            let (model, key, text) = (editor.model(), key.clone(), text.to_owned());
            gtk::glib::spawn_future_local(async move {
                if let Ok(choices) = model.values(key, text).await {
                    show(
                        choices
                            .into_iter()
                            .map(|choice| crate::widgets::forms::Suggestion {
                                text: choice.value,
                                detail: Some(choice.tracks.to_string()),
                            })
                            .collect(),
                    );
                }
            });
        });
    }
}

fn append_draft_fields(
    model: &MetadataEditor,
    entries: &mut Vec<MetadataEntry>,
    locked: &mut Option<adw::SwitchRow>,
) {
    let snapshot = model.snapshot();
    for presented in snapshot.fields {
        let field = presented.field;
        append_named_entry(entries, &field, snapshot.track_count);
    }
    append_lock(
        locked,
        snapshot.locked,
        snapshot.lock_writable,
        snapshot.lock_mixed,
        snapshot.track_count,
    );
}

fn append_named_entry(
    entries: &mut Vec<MetadataEntry>,
    field: &sources::MetadataField,
    count: u64,
) {
    let (value, writable, mixed) = (&field.value, field.writable, field.mixed);
    let mut title = field.label.clone();
    if mixed {
        title = mixed_field_label(&title, count);
    }
    // A number, a list and a rating have rows of their own. Text, a date with its calendar
    // and a vocabulary's choices are an entry row.
    let own = Some(field).filter(|field| {
        field.options.is_empty() || field.kind == sources::MetadataFieldKind::Rating
    });
    let (control, clear, undo) = own.and_then(kinds::Control::of_field).unwrap_or_else(|| {
        let resource = "preferences/dialogs/metadata_field.ui";
        let builder = crate::ui_resource::builder(resource);
        crate::objects!(builder, resource, { entry: adw::EntryRow, clear: gtk::Button, undo: gtk::Button, choose: gtk::MenuButton, choices: gtk::Box, calendar: gtk::MenuButton });
        if !field.options.is_empty() {
            let several = field.kind == sources::MetadataFieldKind::List;
            connect_choices(&entry, &choose, &choices, &field.options, several);
        } else if field.kind == sources::MetadataFieldKind::Date {
            kinds::connect_calendar(&entry, &calendar);
        }
        (kinds::Control::Entry(entry), clear, undo)
    });
    let row = control.row();
    row.set_title(&title);
    control.set_text(if mixed { "" } else { value });
    row.set_sensitive(writable);
    if writable {
        row.set_tooltip_text(None);
    }
    entries.push(MetadataEntry {
        field: field.key.clone(),
        group: compact_field_row_group(&row),
        row,
        control,
        undo,
        clear,
    });
}
/// A field with a fixed vocabulary: its text is chosen from a menu, one value or, for a
/// list, any number of them. The row's text stays the field's value.
fn connect_choices(
    entry: &adw::EntryRow,
    choose: &gtk::MenuButton,
    choices: &gtk::Box,
    options: &[String],
    several: bool,
) {
    entry.set_editable(false);
    choose.set_visible(true);
    let checks = options
        .iter()
        .map(|option| {
            let check = gtk::CheckButton::with_label(option);
            choices.append(&check);
            check
        })
        .collect::<Vec<_>>();
    if !several {
        for check in &checks[1..] {
            check.set_group(Some(&checks[0]));
        }
    }
    let chosen = |text: &str| {
        text.split(';')
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>()
    };
    // The menu shows the row's text each time it opens: undo, clear and lookups change it.
    let opening = Rc::new(Cell::new(false));
    let (weak_entry, shown, syncing) = (entry.downgrade(), checks.clone(), opening.clone());
    choose.connect_active_notify(move |choose| {
        let Some(entry) = weak_entry.upgrade().filter(|_| choose.is_active()) else {
            return;
        };
        let chosen = chosen(&entry.text());
        syncing.set(true);
        for check in &shown {
            check.set_active(
                check
                    .label()
                    .is_some_and(|label| chosen.contains(&label.into())),
            );
        }
        syncing.set(false);
    });
    for check in &checks {
        let (weak_entry, weak_choose, all, opening) = (
            entry.downgrade(),
            choose.downgrade(),
            checks
                .iter()
                .map(|check| check.downgrade())
                .collect::<Vec<_>>(),
            opening.clone(),
        );
        check.connect_toggled(move |check| {
            let Some(entry) = weak_entry.upgrade().filter(|_| !opening.get()) else {
                return;
            };
            // One choice closes the menu; of a radio group only the chosen button answers.
            if !several && !check.is_active() {
                return;
            }
            let text = all
                .iter()
                .filter_map(|check| check.upgrade())
                .filter(|check| check.is_active())
                .filter_map(|check| check.label())
                .map(String::from)
                .collect::<Vec<_>>()
                .join("; ");
            entry.set_text(&text);
            if let Some(choose) = weak_choose.upgrade().filter(|_| !several) {
                choose.popdown();
            }
        });
    }
}

fn append_lock(
    target: &mut Option<adw::SwitchRow>,
    value: Option<bool>,
    writable: bool,
    mixed: bool,
    count: u64,
) {
    let row = adw::SwitchRow::builder()
        .title(if mixed {
            mixed_field_label(&tr("Lock metadata"), count)
        } else {
            tr("Lock metadata")
        })
        .subtitle(tr(
            "Prevent automatic metadata refreshes from replacing these values",
        ))
        .active(value.unwrap_or(false))
        .build();
    row.set_sensitive(writable);
    *target = Some(row);
}

fn connect_editor_changes(editor: &Rc<Editor>) {
    for row in editor.entries.iter() {
        let field = row.field.clone();
        let editor_changed = Rc::downgrade(editor);
        let title = row.row.downgrade();
        row.control.connect_changed(move |text| {
            let Some(editor_changed) = editor_changed.upgrade() else {
                return;
            };
            if editor_changed.updating.get() {
                return;
            }
            let text = text.to_owned();
            if let Err(error) = editor_changed.model().set_field(field.clone(), text) {
                editor_changed.show_error(&error.to_string());
            }
            let state = editor_changed.model().snapshot();
            if let Some(presented) = state
                .fields
                .iter()
                .find(|presented| presented.field.key == field)
            {
                if let Some(title) = title.upgrade() {
                    title.set_title(&presented.field.label);
                }
                refresh_identified_field(&editor_changed, &field, presented.identified);
            }
            refresh_save_state(&editor_changed);
        });
        let weak = Rc::downgrade(editor);
        let field = row.field.clone();
        row.clear.connect_clicked(move |_| {
            if let Some(editor) = weak.upgrade() {
                if let Err(error) = editor.model().set_field(field.clone(), String::new()) {
                    editor.show_error(&error.to_string());
                }
                refresh_editor_fields(&editor);
                refresh_save_state(&editor);
            }
        });
        let field = row.field.clone();
        let editor_undo = Rc::downgrade(editor);
        row.undo.connect_clicked(move |_| {
            let Some(editor_undo) = editor_undo.upgrade() else {
                return;
            };
            if !editor_undo.can_leave_draft() {
                return;
            }
            editor_undo.set_busy(true, &tr("Save"));
            let model = editor_undo.model().clone();
            let field = field.clone();
            let weak = Rc::downgrade(&editor_undo);
            // A reset is quick work on the editor's own state: the page stays as it is.
            gtk::glib::spawn_future_local(async move {
                let result = model.reset_field(field).await;
                if let Some(editor) = weak
                    .upgrade()
                    .filter(|editor| Arc::ptr_eq(&editor.model(), &model))
                {
                    if let Err(error) = result {
                        editor.show_error(&error.to_string());
                    }
                    editor.set_busy(false, &tr("Save"));
                    refresh_editor_fields(&editor);
                    refresh_save_state(&editor);
                    editor.changed();
                }
            });
        });
    }
    if let Some(locked) = &editor.locked {
        let editor = Rc::downgrade(editor);
        locked.connect_active_notify(move |locked| {
            let Some(editor) = editor.upgrade() else {
                return;
            };
            if editor.updating.get() {
                return;
            }
            if let Err(error) = editor.model().set_locked(locked.is_active()) {
                editor.show_error(&error.to_string());
            }
            refresh_save_state(&editor);
        });
    }
}

fn refresh_editor_fields(editor: &Editor) {
    editor.updating.set(true);
    let snapshot = editor.model().snapshot();
    for row in &editor.entries {
        if let Some(presented) = snapshot
            .fields
            .iter()
            .find(|field| field.field.key == row.field)
        {
            let field = &presented.field;
            row.group
                .set_visible(field.writable || !field.value.is_empty() || field.mixed);
            row.row.set_title(if field.mixed {
                &presented.mixed_label
            } else {
                &field.label
            });
            row.control
                .set_text(if field.mixed { "" } else { &field.value });
            row.row.set_sensitive(!editor.busy.get() && field.writable);
            refresh_identified_field(editor, &field.key, presented.identified);
        } else {
            row.group.set_visible(false);
        }
    }
    editor.lock_group.set_visible(snapshot.lock_writable);
    if let Some(locked) = &editor.locked {
        locked.set_active(snapshot.locked.unwrap_or(false));
        locked.set_sensitive(snapshot.lock_writable && !editor.busy.get());
    }
    if snapshot.track_count > 1 {
        editor.scope_label.set_label(&snapshot.scope_summary);
        editor.scope_label.set_visible(true);
        editor.scope_spacer.set_visible(false);
    } else {
        editor.scope_label.set_visible(false);
        editor.scope_spacer.set_visible(true);
    }
    editor.lookup_actions.set_visible(snapshot.track_count > 1 || editor.lookup.property::<bool>("visible"));
    editor.updating.set(false);
    refresh_pages(editor, &snapshot);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FieldPage {
    General,
    Details,
    Catalog,
}

/// Route each existing draft field once. Unknown/provider-specific fields
/// remain editable on General rather than silently disappearing.
fn field_page(key: &str) -> FieldPage {
    if key.starts_with("musicbrainz_") || key.starts_with("theaudiodb_") {
        return FieldPage::Catalog;
    }
    match key {
        "sort_title" | "artist_sort" | "album_artist_sort" | "album_sort" | "composer_sort"
        | "recording_date" | "release_date" | "original_release_date" | "grouping"
        | "compilation" | "release_type" | "secondary_release_types" | "collections"
        | "tags" | "catalog_number" => FieldPage::Catalog,
        "composer" | "performer" | "label" | "labels" | "copyright" | "comment" | "mood"
        | "key" | "rating" | "bpm" | "disc_subtitle" | "country" | "style" | "studios"
        | "studio" => FieldPage::Details,
        _ => FieldPage::General,
    }
}

fn refresh_pages(editor: &Editor, snapshot: &rufin_core::metadata::MetadataEditorSnapshot) {
    let model = editor.model();
    let single = snapshot.selected_count == 1;
    let track = model.draft.kind == sources::SourceEntityKind::Track;
    let has_fields = |page| {
        snapshot.fields.iter().any(|presented| {
            let field = &presented.field;
            field_page(&field.key) == page
                && (field.writable || !field.value.is_empty() || field.mixed)
        })
    };
    let details = has_fields(FieldPage::Details);
    let catalog = has_fields(FieldPage::Catalog);
    // Preserve existing draft/tab when possible. Only single-track operations
    // require a single selection; shared batch fields keep their own tabs.
    editor.detail_page.set_visible(details);
    editor.catalog_page.set_visible(catalog);
    editor.artwork_page.set_visible(single);
    editor.lyrics_page.set_visible(single && track);
    editor.file_page.set_visible(single && track);
    editor.page_switcher_host.set_visible(details || catalog || single);
}

fn refresh_identified_field(editor: &Editor, field: &str, identified: bool) {
    let row = editor
        .entries
        .iter()
        .find(|row| row.field == field)
        .expect("identified metadata field belongs to this draft");
    row.undo.set_visible(identified);
    let snapshot = editor.model().snapshot();
    if let Some(presented) = snapshot
        .fields
        .iter()
        .find(|presented| presented.field.key == field)
    {
        let original = if presented.original_mixed {
            mixed_field_label(&presented.field.label, snapshot.track_count)
        } else {
            presented.original_value.clone()
        };
        let label = tr_with("Original: {value}", &[("value", original.as_str())]);
        row.undo.set_tooltip_text(Some(&label));
    }
    if identified {
        row.row.add_css_class("metadata-identified-change");
    } else {
        row.row.remove_css_class("metadata-identified-change");
    }
}
fn refresh_save_state(editor: &Editor) {
    let state = editor.model().snapshot();
    let editable = !editor.busy.get() && state.committed.is_none();
    editor.artwork.sync_export(editable && editor.model().artwork().is_some());
    let dirty = state.committed.is_none()
        && (state.has_changes
            || !editor.lyrics.valid()
            || editor.artwork.pending()
            || editor.model().track_batch().is_some_and(|batch| batch.has_changes()));
    editor.save_state.set_label(&tr("Unsaved changes"));
    editor.save_state.set_visible(dirty);
    editor
        .save
        .set_sensitive(editable && !editor.artwork.pending() && editor.lyrics.valid() && state.has_changes);
    editor.lookup.set_sensitive(
        editable && state.external_lookup_allowed && editor.lyrics.valid() && !editor.artwork.pending(),
    );
}

fn connect_save(dialog: &adw::Dialog, editor: &Rc<Editor>) {
    let dialog = dialog.downgrade();
    let save = editor.save.clone();
    let editor = Rc::downgrade(editor);
    save.connect_clicked(move |_| {
        let Some(editor) = editor.upgrade() else {
            return;
        };
        if !editor.can_leave_draft() {
            return;
        }
        lyrics::commit(&editor);
        if !editor.can_leave_draft() {
            return;
        }
        editor.lyrics.cancel();
        editor.set_busy(true, &tr("Saving..."));
        let model = editor.model().clone();
        let editor = Rc::downgrade(&editor);
        let dialog = dialog.clone();
        gtk::glib::spawn_future_local(async move {
            let response: Result<bool, sources::SourceMetadataError> = async {
                if model.draft.kind == sources::SourceEntityKind::Track
                    || model.track_batch().is_some()
                    || model.artwork_changed()
                {
                    let summary = model.prepare_save().await?;
                    let Some(current) = editor.upgrade() else {
                        return Ok(false);
                    };
                    current.changed();
                    drop(current);
                    if summary.tracks == 0 {
                        return Ok(false);
                    }
                    let resource = "preferences/dialogs/metadata.ui";
                    let builder = crate::ui_resource::builder(resource);
                    let confirm: adw::AlertDialog = builder
                        .object("save_confirmation")
                        .expect("metadata save confirmation");
                    confirm.set_heading(Some(&summary.message));
                    if model.artwork_changed()
                        && model.snapshot().artwork_storage == sources::ArtworkStorage::Folder
                    {
                        confirm.set_body(&tr("Folder artwork is shared by tracks in this folder. Saving or removing it may affect their covers. Embedded artwork is not changed."));
                    }
                    let Some(parent) = dialog.upgrade() else {
                        return Ok(false);
                    };
                    if confirm.choose_future(Some(&parent)).await != "save" {
                        return Ok(false);
                    }
                }
                let model = model.save().await?;
                if model.track_batch().is_some_and(|batch| batch.has_changes()) {
                    if let Some(editor) = editor.upgrade() {
                        editor.rebind(model);
                        editor.changed();
                    }
                    Ok(false)
                } else {
                    Ok(true)
                }
            }
            .await;
            let Some(editor) = editor.upgrade() else {
                return;
            };
            match response {
                Ok(true) => {
                    if let Some(dialog) = dialog.upgrade() {
                        dialog.force_close();
                    }
                }
                Ok(false) => {
                    editor.set_busy(false, &tr("Save"));
                    refresh_save_state(&editor);
                    if editor.pages.visible_child_name().as_deref() == Some("lyrics") {
                        lyrics::activate(&editor);
                    }
                }
                Err(error) => {
                    editor.show_error(&error.to_string());
                    if let Some(fully_saved) = editor.model().snapshot().committed {
                        editor.finish_committed_save(fully_saved);
                    } else {
                        refresh_editor_fields(&editor);
                        editor.set_busy(false, &tr("Save"));
                        refresh_save_state(&editor);
                        if editor.pages.visible_child_name().as_deref() == Some("lyrics") {
                            lyrics::activate(&editor);
                        }
                    }
                }
            }
        });
    });
}

impl Editor {
    /// Live close policy. Invalid lyrics may exist only in the UI buffer, and a
    /// cover selection may still be in flight; neither is allowed to vanish unnoticed.
    fn close_decision(&self) -> close::Decision {
        if self.busy.get() {
            // Do not read a potentially locked batch record during a save.
            return close::decision(!self.finished_commit.get(), false);
        }
        let snapshot = self.model().snapshot();
        close::decision(false, snapshot.committed.is_none()
            && (snapshot.has_changes || !self.lyrics.valid() || self.artwork.pending()))

    }

    /// Changing batch scope or opening lookup must not discard a UI-only draft.
    fn can_leave_draft(&self) -> bool {
        if self.busy.get() {
            return false;
        }
        if !self.lyrics.valid() || self.artwork.pending() {
            self.show_error(&tr("Correct the lyrics or finish selecting artwork before continuing."));
            return false;
        }
        true
    }

    fn model(&self) -> Arc<MetadataEditor> {
        self.model.borrow().clone()
    }

    fn rebind(self: &Rc<Self>, model: Arc<MetadataEditor>) {
        artwork::cancel(self);
        self.lyrics.cancel();
        self.model.replace(model);
        self.lyrics.reset();
        self.file.reset();
        self.status.set_visible(false);
        refresh_editor_fields(self);
        refresh_save_state(self);
        identity::refresh(self);
        artwork::refresh(self);
        if self.pages.visible_child_name().as_deref() == Some("file") {
            file::activate(self);
        }
        if self.pages.visible_child_name().as_deref() == Some("lyrics") {
            lyrics::activate(self);
        }
    }

    fn changed(&self) {
        if let Some(changed) = &self.on_change {
            changed();
        }
    }

    fn set_busy(&self, busy: bool, label: &str) {
        self.busy.set(busy);
        self.finished_commit.set(false);
        if let Some(controls) = &self.scope_controls {
            controls.set_sensitive(!busy);
        }
        self.artwork.set_busy(busy);
        self.lyrics.set_busy(busy);
        self.lyrics.refresh_timing(self);
        refresh_save_state(self);
        self.cancel.set_sensitive(!busy);
        for row in self.entries.iter() {
            row.row.set_sensitive(!busy && self.writable(&row.field));
        }
        if let Some(locked) = &self.locked {
            locked.set_sensitive(!busy && self.model().snapshot().lock_writable);
        }
        if busy {
            self.save.set_label(label);
        } else {
            self.save.set_label(&tr("Save"));
        }
    }
    fn show_error(&self, message: &str) {
        self.status.set_label(message);
        self.status.set_tooltip_text(Some(message));
        self.status.set_visible(true);
    }

    fn finish_committed_save(&self, fully_saved: bool) {
        self.busy.set(true);
        self.finished_commit.set(true);
        self.artwork.set_busy(true);
        self.lookup.set_sensitive(false);
        self.save.set_sensitive(false);
        self.save
            .set_label(&if fully_saved { tr("Saved") } else { tr("Save") });
        self.cancel.set_sensitive(true);
        self.cancel.set_label(&tr("Close"));
        self.save_state.set_visible(false);
        for row in self.entries.iter() {
            row.row.set_sensitive(false);
        }
        if let Some(locked) = &self.locked {
            locked.set_sensitive(false);
        }
    }
    fn writable(&self, field: &str) -> bool {
        self.model()
            .draft
            .fields
            .iter()
            .any(|candidate| candidate.key == field && candidate.writable)
    }
}

/// Opens the editor of `item`, on its picture when `artwork_page`.
pub(crate) fn present_metadata_dialog(shell: &Rc<Shell>, item: MetadataItemId, artwork_page: bool) {
    let page = if artwork_page { InitialPage::Artwork } else { InitialPage::General };
    present_metadata_dialog_on(shell, item, page, None);
}

pub(crate) fn present_lyrics_metadata_dialog(shell: &Rc<Shell>, media_uri: String) {
    present_metadata_dialog_on(shell, MetadataItemId::Track(media_uri), InitialPage::Lyrics, None);
}

#[derive(Clone)]
struct DroppedArtwork {
    file: gtk::gio::File,
    still_current: Rc<dyn Fn() -> bool>,
}

/// A cover target accepts exactly one local file, not a media drag payload.
/// Format validation is performed by the existing decoder, not by extension.
fn single_local_artwork(files: &[gtk::gio::File]) -> Option<gtk::gio::File> {
    match files {
        [file] if file.path().is_some() => Some(file.clone()),
        _ => None,
    }
}

pub(crate) fn install_artwork_file_drop(
    zone: &impl IsA<gtk::Widget>,
    receive: impl Fn(Option<gtk::gio::File>) -> bool + 'static,
) {
    let target = gtk::DropTarget::new(gtk::gdk::FileList::static_type(), gtk::gdk::DragAction::COPY);
    target.set_propagation_phase(gtk::PropagationPhase::Capture);
    target.connect_drop(move |_, value, _, _| {
        let Ok(list) = value.get::<gtk::gdk::FileList>() else { return false };
        receive(single_local_artwork(&list.files()))
    });
    zone.add_controller(target);
}

/// Open the album-scope draft with the dropped file. Recheck the originating
/// cover after asynchronous editor loading; never apply it to another album.
pub(crate) fn present_dropped_album_artwork(
    shell: &Rc<Shell>,
    item: MetadataItemId,
    file: gtk::gio::File,
    still_current: impl Fn() -> bool + 'static,
) {
    if !matches!(&item, MetadataItemId::Album(_)) {
        return;
    }
    present_metadata_dialog_on(
        shell, item, InitialPage::Artwork,
        Some(DroppedArtwork { file, still_current: Rc::new(still_current) }),
    );
}

fn present_metadata_dialog_on(
    shell: &Rc<Shell>,
    item: MetadataItemId,
    initial_page: InitialPage,
    dropped: Option<DroppedArtwork>,
) {
    if dropped.as_ref().is_some_and(|drop| !(drop.still_current)()) {
        return;
    }
    let source = shell.products.source.clone();
    let selected = item.clone();
    if let Some(load) = shell.selected_ui.metadata_load.borrow_mut().take() {
        load.abort();
    }
    let weak_shell = Rc::downgrade(shell);
    let load = gtk::glib::spawn_future_local(async move {
        let editor = MetadataEditor::open(source, selected).await;
        let Some(shell) = weak_shell.upgrade() else {
            return;
        };
        if dropped.as_ref().is_some_and(|drop| !(drop.still_current)()) {
            return;
        }
        match editor {
            Ok(editor) => {
                let initial_file = dropped.as_ref().map(|drop| drop.file.clone());
                let dialog = if let Some(batch) = editor.track_batch() {
                    let weak = Rc::downgrade(&shell);
                    let on_error = Rc::new(move |error, retry| {
                        if let Some(shell) = weak.upgrade() {
                            track_metadata_error(&shell, retry, error);
                        }
                    });
                    build_batch_dialog(
                        batch,
                        shell.products.runtime.clone(),
                        on_error,
                        initial_page,
                        shell.products.playback.clone(),
                        initial_file,
                    )
                } else {
                    build_dialog(editor, shell.products.runtime.clone(), initial_page, shell.products.playback.clone(), initial_file)
                };
                shell.present_selected_dialog(&dialog);
            }
            Err(error) => {
                let retry_shell = Rc::downgrade(&shell);
                track_metadata_error(
                    &shell,
                    Rc::new(move || {
                        if let Some(shell) = retry_shell.upgrade() {
                            present_metadata_dialog_on(&shell, item.clone(), initial_page, dropped.clone());
                        }
                    }),
                    error,
                );
            }
        }
    });
    shell.selected_ui.metadata_load.replace(Some(load));
}
pub(crate) fn present_track_metadata_dialog(
    shell: &Rc<Shell>,
    selection: library::MemberSelection,
) {
    let source = shell.products.source.clone();
    if let Some(load) = shell.selected_ui.metadata_load.borrow_mut().take() {
        load.abort();
    }
    let weak = Rc::downgrade(shell);
    let retry_selection = selection.clone();
    let load = gtk::glib::spawn_future_local(async move {
        let result =
            rufin_core::metadata::MetadataBatch::open(source, std::sync::Arc::new(selection)).await;
        let Some(shell) = weak.upgrade() else { return };
        match result {
            Ok(batch) => {
                let weak = Rc::downgrade(&shell);
                let on_error = Rc::new(move |error, retry| {
                    if let Some(shell) = weak.upgrade() {
                        track_metadata_error(&shell, retry, error);
                    }
                });
                shell.present_selected_dialog(&build_batch_dialog(
                    batch,
                    shell.products.runtime.clone(),
                    on_error,
                    InitialPage::General,
                    shell.products.playback.clone(),
                    None,
                ));
            }
            Err(error) => {
                let weak = Rc::downgrade(&shell);
                track_metadata_error(
                    &shell,
                    Rc::new(move || {
                        if let Some(shell) = weak.upgrade() {
                            present_track_metadata_dialog(&shell, retry_selection.clone());
                        }
                    }),
                    error,
                );
            }
        }
    });
    shell.selected_ui.metadata_load.replace(Some(load));
}

fn track_metadata_error(shell: &Rc<Shell>, retry: Rc<dyn Fn()>, error: SourceMetadataError) {
    match error {
        SourceMetadataError::LocalAccessRequired {
            source_id,
            source_path,
        } => {
            if let Some(selected) = shell
                .selected_library()
                .as_deref()
                .filter(|selected| selected.source_id == source_id)
                .cloned()
            {
                present_local_access_recovery(shell, selected, &source_path, retry);
            } else {
                shell
                    .control_feedback
                    .show_feedback_toast(tr(msgid("Metadata editing requires Local access")));
            }
        }
        SourceMetadataError::Unavailable => shell
            .control_feedback
            .show_feedback_toast(tr(msgid("Metadata editing is no longer available"))),
        error => shell
            .control_feedback
            .show_feedback_toast(error.to_string()),
    }
}

fn present_local_access_recovery(
    shell: &Rc<Shell>,
    selected: rufin_core::runtime::SelectedLibrary,
    source_path: &str,
    on_success: Rc<dyn Fn()>,
) {
    let resource = "preferences/dialogs/metadata.ui";
    let builder = crate::ui_resource::builder(resource);
    crate::objects!(builder, resource, {
        recovery_dialog: adw::Dialog,
        recovery_header: adw::HeaderBar,
        recovery_content: gtk::Box,
    });
    crate::widgets::controls::configure_dialog_header(&recovery_header);
    recovery_dialog.set_content_width(large_popup_content_width(650));
    let retry_requested = Rc::new(Cell::new(false));
    recovery_dialog.connect_closed({
        let retry_requested = Rc::clone(&retry_requested);
        move |_| {
            if retry_requested.replace(false) {
                let on_success = Rc::clone(&on_success);
                gtk::glib::idle_add_local_once(move || on_success());
            }
        }
    });
    let close = recovery_dialog.downgrade();
    let retry: Rc<dyn Fn()> = Rc::new(move || {
        retry_requested.set(true);
        if let Some(dialog) = close.upgrade() {
            dialog.close();
        }
    });
    let pairs = shell
        .source
        .configured
        .borrow()
        .local_access
        .iter()
        .find(|summary| summary.source_id == selected.source_id)
        .map(|summary| summary.pairs.clone())
        .unwrap_or_default();
    crate::widgets::local_access::LocalAccessEditor::mount(
        &shell.products.source,
        &shell.chrome.window,
        selected.source_id.clone(),
        pairs,
        Some(source_path.to_owned()),
        &recovery_content,
        retry,
    );
    shell.present_selected_dialog(&recovery_dialog);
}

#[cfg(test)]
mod field_page_tests {
    use super::{FieldPage, field_page};

    #[test]
    fn freequency_metadata_pages_route_known_and_provider_fields_without_dropping_them() {
        for key in ["title", "artist", "album", "album_artist", "genre", "year", "track_number", "disc_number", "provider_specific"] {
            assert_eq!(field_page(key), FieldPage::General, "{key}");
        }
        for key in ["composer", "label", "copyright", "comment", "mood", "key", "rating"] {
            assert_eq!(field_page(key), FieldPage::Details, "{key}");
        }
        for key in ["musicbrainz_recording_id", "theaudiodb_artist_id", "release_date", "grouping", "compilation", "artist_sort"] {
            assert_eq!(field_page(key), FieldPage::Catalog, "{key}");
        }
    }
}

#[cfg(test)]
mod artwork_drop_tests {
    use super::*;

    #[test]
    fn freequency_artwork_drop_requires_one_local_file() {
        let local = gtk::gio::File::for_path("cover.jxl");
        let remote = gtk::gio::File::for_uri("https://example.invalid/art.png");
        assert!(single_local_artwork(&[]).is_none());
        assert!(single_local_artwork(&[local.clone(), local.clone()]).is_none());
        assert!(single_local_artwork(&[remote]).is_none());
        assert_eq!(single_local_artwork(&[local.clone()]).unwrap().path(), local.path());
    }
}
