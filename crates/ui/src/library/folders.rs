use std::{cell::RefCell, rc::Rc};

use library::Row;

use adw::prelude::*;
use gtk::subclass::prelude::ObjectSubclassIsExt;
use localization::{msgid, tr};

use crate::library::{CatalogUi, LibraryField, LibraryLayout, LibraryListKey};
use crate::library::collections::{LibraryCollectionProjection, LibraryPresentationProjection};

mod grid;
use crate::widgets::interactions::install_context_menu_openers;
use crate::widgets::mounted_route::MountedRoute;
use rufin_core::view::Opened;

use crate::widgets::view_model::{Rows, connect_row_bind};
use rufin_core::route::{FolderPathItem, Route};
use rufin_core::source::folders::{FolderStatus, folder_status, row_folder_index};
use rufin_core::runtime::SelectedLibrary;

type FolderResume = Rc<dyn Fn()>;

crate::composite_box!(
    pub FoldersRouteView,
    folders_route_view_imp,
    "RufinFoldersRouteView",
    "/app/rufin/rufin/ui/routes/folders.ui",
    {
        toolbar_host: gtk::Box,
        breadcrumb_host: gtk::Box,
    }
);

fn folder_table_initial_width(route_width: i32) -> i32 {
    route_width
        .saturating_sub(crate::library::route_layout::PRIMARY_ROUTE_HORIZONTAL_INSET)
        .max(1)
}

impl CatalogUi {
    pub fn folders_route(self: &Rc<Self>, path: Vec<FolderPathItem>, read: Opened) -> MountedRoute {
        // Only a successfully opened, still-selected folder may update the saved path.
        if read.view.folder_index().is_some()
            && let Some(selected) = read.view.selected()
            && SelectedLibrary::same(Some(selected), self.selected_library().as_deref(), true)
        {
            let remember = {
                let settings = self.settings.current.borrow();
                !settings.application.private_mode
                    && settings.folder_navigation.path(&selected.source_id,
                        selected.music_folder_object_id.as_deref()).unwrap_or_default() != path.as_slice()
            };
            if remember {
                self.settings.update_app_settings("FREEQUENCY folder path", |settings| {
                    !settings.application.private_mode && settings.folder_navigation.remember(
                        &selected.source_id, selected.music_folder_object_id.as_deref(), &path,
                    )
                });
            }
        }
        let wrapper = FoldersRouteView::new();
        let search = gtk::SearchEntry::new();
        crate::widgets::controls::configure_search_entry(&search);
        search.set_placeholder_text(Some(&tr("Search current folder")));
        let toolbar = self.library_toolbar_projection_without_detail(
            LibraryListKey::Folders,
            Some(search.clone()),
            crate::library::available_sort_fields(LibraryListKey::Folders),
        );
        wrapper.imp().toolbar_host.append(&toolbar.widget());
        let breadcrumb = folder_path_switcher(self, &path);
        wrapper.imp().breadcrumb_host.append(&breadcrumb);
        let tree_toggle = gtk::ToggleButton::with_label(&tr(msgid("Folder tree")));
        tree_toggle.set_tooltip_text(Some(&tr(msgid("Folder tree"))));
        tree_toggle.add_css_class("flat");
        wrapper.imp().breadcrumb_host.append(&tree_toggle);
        // A local root-page action, not a new sidebar destination. Delegate
        // physical folder selection to the native picker and the existing indexer.
        if path.is_empty()
            && let Some(selected) = read.view.selected()
            && selected.music_folder_object_id.is_none()
            && self.products.source.configuration(&selected.source_id).is_some_and(|config| config.is_local())
        {
            let add = gtk::Button::with_label(&tr(msgid("Add Folder")));
            add.add_css_class("flat");
            add.set_tooltip_text(Some(&tr(msgid("Add to library"))));
            let shell = Rc::downgrade(self.shell());
            let selected = selected.clone();
            add.connect_clicked(move |_| {
                let Some(shell) = shell.upgrade() else { return };
                let selected = selected.clone();
                gtk::glib::spawn_future_local(async move {
                    if !SelectedLibrary::same(Some(&selected), shell.products.source.selected_library().as_ref(), true) { return; }
                    let chooser = gtk::FileDialog::builder().title(tr("Select Music Folder")).build();
                    let Ok(folder) = chooser.select_folder_future(Some(&shell.chrome.window)).await else { return; };
                    let Some(path) = folder.path() else { return; };
                    if !SelectedLibrary::same(Some(&selected), shell.products.source.selected_library().as_ref(), true) { return; }
                    let source = shell.products.source.clone();
                    let result = shell.products.runtime.spawn(async move {
                        source.add_external_local_folder(&selected, path).await
                    }).await;
                    match result {
                        Ok(Ok(())) => {},
                        Ok(Err(error)) => shell.control_feedback.show_feedback_toast(error),
                        Err(error) => shell.control_feedback.show_feedback_toast(error.to_string()),
                    }
                });
            });
            wrapper.imp().breadcrumb_host.append(&add);
        }
        let tree = folder_tree_branch(self, &path);
        wrapper.append(&tree);
        let status = gtk::Label::new(None);
        status.set_xalign(0.0);
        status.set_margin_start(10);
        status.set_margin_end(10);
        status.set_ellipsize(gtk::pango::EllipsizeMode::End);
        status.add_css_class("caption");
        status.set_visible(false);
        wrapper.append(&status);
        let (content, rows, resume, refresh, status_update, collection) =
            folder_page(self, search.clone(), status, read);
        wrapper.append(&content);
        let tree_toggle_for_cycle = tree_toggle.clone();
        let original_cycle = toolbar.layout_cycle();
        let layout_cycle = Rc::new(move || {
            if tree_toggle_for_cycle.is_active() {
                tree_toggle_for_cycle.set_active(false);
            } else {
                original_cycle();
            }
        });
        let syncing = Rc::new(std::cell::Cell::new(false));
        let apply_mode: FolderResume = {
            let shell = Rc::downgrade(self);
            let tree_toggle = tree_toggle.downgrade();
            let syncing = syncing.clone();
            Rc::new(move || {
                let (Some(shell), Some(tree_toggle)) = (shell.upgrade(), tree_toggle.upgrade()) else { return };
                let settings = shell.settings.current.borrow();
                let active = settings.folder_navigation.tree;
                syncing.set(true);
                tree_toggle.set_active(active);
                syncing.set(false);
                tree.set_visible(active);
                breadcrumb.set_visible(!active);
                toolbar.set_layout_control_visible(!active);
                toolbar.apply(LibraryListKey::Folders, &folder_presentation_settings(&settings));
            })
        };
        apply_mode();
        let resume: FolderResume = Rc::new(move || {
            apply_mode();
            resume();
        });
        {
            let shell = Rc::downgrade(self);
            let resume = resume.clone();
            tree_toggle.connect_toggled(move |button| {
                if syncing.get() { return; }
                let Some(shell) = shell.upgrade() else { return };
                shell.settings.set_app_setting("FREEQUENCY folder tree", button.is_active(),
                    |settings| &mut settings.folder_navigation.tree);
                resume();
            });
        }
        MountedRoute::new(wrapper.upcast(), resume)
            .with_catalog_refresh(refresh)
            .with_source_status(status_update)
            .with_search(search)
            .with_layout_cycle(layout_cycle)
            .with_item_navigation(collection.item_navigation())
            .with_initial_demand({
                let rows = rows.clone();
                Rc::new(move || rows.resume_initial_demand())
            })
            .with_rows(&rows)
    }
}

fn folder_presentation_settings(settings: &rufin_core::settings::app::Settings) -> crate::library::LibraryListSettings {
    let mut list = settings.library_list(LibraryListKey::Folders);
    if settings.folder_navigation.tree {
        list.layout = LibraryLayout::Row;
    }
    list
}

fn folder_page(
    shell: &Rc<CatalogUi>,
    search: gtk::SearchEntry,
    status: gtk::Label,
    mut read: Opened,
) -> (gtk::Widget, Rows<Row>, FolderResume, FolderResume, FolderResume, LibraryCollectionProjection) {
    search.set_visible(true);
    // Child folders, then the folder's tracks, as the View lists them.
    let rows = Rows::over_view(shell.products.runtime.clone(), &mut read);
    let settings = folder_presentation_settings(&shell.settings.current.borrow());
    // Both presentations use the same sparse read and selection. Only the
    // active presentation owns realized cells; no second query or filesystem scan.
    let selection = gtk::SingleSelection::new(Some(rows.list_model()));
    selection.set_autoselect(false);
    selection.set_can_unselect(true);
    let playing = crate::widgets::recycled_cells::TrackRowPlayingIndicator::new();
    shell.register_playing_rows(&rows, &playing);
    let build = {
        let shell = Rc::clone(shell);
        let rows = rows.clone();
        Rc::new(move |layout| {
            let settings = shell.settings.current.borrow().library_list(LibraryListKey::Folders);
            match layout {
                LibraryLayout::Grid => LibraryPresentationProjection::Grid(grid::folder_grid(
                    &shell, rows.clone(), selection.clone(), &settings.grid_fields,
                )),
                LibraryLayout::Row | LibraryLayout::Detail => LibraryPresentationProjection::Row(folder_table(
                    &shell, rows.clone(), folder_table_initial_width(shell.route_width()),
                    &settings.row_fields, selection.clone(), playing.clone(),
                )),
            }
        })
    };
    let collection = LibraryCollectionProjection::new(settings.clone(), build);
    let table_view = collection.scrolling_widget();
    let table_stack = gtk::Stack::new();
    table_stack.set_hexpand(true);
    table_stack.set_vexpand(true);
    table_stack.add_named(&table_view, Some("content"));
    table_stack.add_named(&folder_empty_view(shell, &tr(msgid("Nothing in this folder"))), Some("empty"));
    table_stack.add_named(
        &folder_empty_view(shell, &tr(msgid("Reconnect the source and refresh."))),
        Some("unavailable"),
    );
    let no_results = gtk::Label::new(Some(&tr("No results")));
    no_results.add_css_class("empty-state");
    no_results.set_vexpand(true);
    table_stack.add_named(&no_results, Some("search-empty"));
    let status_update: FolderResume = {
        let shell = Rc::downgrade(shell);
        let stack = table_stack.downgrade();
        let status = status.downgrade();
        let search = search.downgrade();
        let rows = rows.clone();
        let previous_row_notices = RefCell::new(None);
        Rc::new(move || {
            let (Some(shell), Some(stack), Some(status), Some(search)) =
                (shell.upgrade(), stack.upgrade(), status.upgrade(), search.upgrade())
            else { return };
            let state = rows.view().and_then(|view| {
                let selected = view.selected()?;
                if !SelectedLibrary::same(
                    Some(selected), shell.products.source.selected_library().as_ref(), true,
                ) {
                    return None;
                }
                let Route::Folders { path } = view.route() else { return None };
                folder_status(
                    selected, path, view.folder_index()?,
                    &shell.source.configured.borrow(), &shell.source.operation.borrow(),
                )
            });
            let unavailable = matches!(state, Some(
                FolderStatus::FolderUnavailable | FolderStatus::SomeFoldersUnavailable | FolderStatus::SourceUnavailable
            ));
            // Progress counters alone do not invalidate cells, and no file/index reads run here.
            let row_notices = {
                let configured = shell.source.configured.borrow();
                let operation = shell.source.operation.borrow();
                let source = configured.selected_source_id.clone();
                let unreachable = configured.sources.iter().any(|entry| Some(&entry.id) == source.as_ref() && entry.unreachable);
                let refreshing = matches!(&*operation, rufin_core::runtime::source::SourceOperation::Refreshing { source_id, .. }
                    if Some(source_id) == source.as_ref());
                let unavailable_roots = configured.local_folders.iter()
                    .filter(|root| root.unavailable).map(|root| root.root.clone()).collect::<Vec<_>>();
                (source, unreachable, refreshing, unavailable_roots)
            };
            let previous = previous_row_notices.replace(Some(row_notices.clone()));
            if previous.is_some_and(|previous| previous != row_notices) {
                rows.update(|row| matches!(row, Row::Folder(_)), |_| {});
            }
            let message = state.map(folder_status_message).unwrap_or_default();
            if status.text().as_str() != message.as_str() {
                status.set_text(&message);
                status.set_tooltip_text((!message.is_empty()).then_some(message.as_str()));
            }
            status.set_visible(!message.is_empty());
            stack.set_visible_child_name(if unavailable && rows.is_empty() {
                "unavailable"
            } else {
                folder_page_child(rows.is_empty(), search.text().as_str())
            });
        })
    };
    status_update();
    let apply = {
        let status_update = status_update.clone();
        move |_| status_update()
    };
    let reads = crate::library::routes::PageReads::new(
        &rows,
        crate::library::routes::list_inputs(&search),
        apply,
    );
    crate::library::routes::connect_list_search(&search, &reads);
    let resume = {
        let shell = Rc::downgrade(shell);
        let rows = rows.clone();
        let reads = reads.clone();
        let previous_fields = RefCell::new(settings.row_fields);
        let collection = collection.clone();
        Rc::new(move || {
            let Some(shell) = shell.upgrade() else { return };
            let settings = folder_presentation_settings(&shell.settings.current.borrow());
            let name_changed = folder_name_field(&previous_fields.borrow())
                != folder_name_field(&settings.row_fields);
            collection.apply_settings(&settings);
            if name_changed {
                rows.update(|row| matches!(row, Row::Folder(_)), |_| {});
            }
            previous_fields.replace(settings.row_fields);
            reads.resume(&shell.settings.current.borrow());
        }) as FolderResume
    };
    let refresh = Rc::new(move || reads.refresh()) as FolderResume;
    (table_stack.upcast(), rows, resume, refresh, status_update, collection)
}

fn folder_status_message(state: FolderStatus) -> String {
    tr(match state {
        FolderStatus::Indexed => msgid("Folder indexed"),
        FolderStatus::NotIndexed => msgid("Folder not indexed"),
        FolderStatus::Unknown => msgid("Folder index status unknown"),
        FolderStatus::Refreshing => msgid("Library update in progress"),
        FolderStatus::FolderUnavailable => msgid("Folder or drive unavailable"),
        FolderStatus::SomeFoldersUnavailable => msgid("Some folders are unavailable"),
        FolderStatus::SourceUnavailable => msgid("Source unavailable"),
    })
}

fn folder_row_status(shell: &CatalogUi, rows: &Rows<Row>, row: &Row) -> Option<String> {
    let Row::Folder(folder) = row else { return None };
    let view = rows.view()?;
    let selected = view.selected()?;
    if !SelectedLibrary::same(Some(selected), shell.products.source.selected_library().as_ref(), true) {
        return None;
    }
    let Route::Folders { path } = view.row_route(row)? else { return None };
    folder_status(selected, &path, row_folder_index(folder),
        &shell.source.configured.borrow(), &shell.source.operation.borrow())
        .map(folder_status_message)
}

fn folder_page_child(empty: bool, search: &str) -> &'static str {
    if !empty {
        "content"
    } else if search.trim().is_empty() {
        "empty"
    } else {
        "search-empty"
    }
}

fn folder_table(
    shell: &Rc<CatalogUi>,
    rows: Rows<Row>,
    initial_width: i32,
    fields: &[LibraryField],
    selection: gtk::SingleSelection,
    playing: crate::widgets::recycled_cells::TrackRowPlayingIndicator,
) -> crate::library::collections::CollectionTableProjection {
    let column_shell = Rc::clone(shell);
    let column_rows = rows.clone();
    let activate_shell = Rc::clone(shell);
    let activate_rows = rows.clone();
    let activate = move |position: u32, row: Row| {
        activate_folder_row(&activate_shell, &activate_rows, position, row);
    };
    let table = crate::library::collections::dynamic_collection_table(
        shell,
        LibraryListKey::Folders,
        rows.list_model(),
        fields,
        Vec::new(),
        move |field| folder_column(&column_shell, column_rows.clone(), &playing, field),
        |field| super::columns::track_column_width(LibraryListKey::Folders, field),
        Some(Box::new(activate)),
        Some(selection.upcast()),
        initial_width,
    );
    let widget = table.widget();
    widget.add_css_class("folder-table");
    widget.add_css_class("folders-table");
    widget.add_css_class("data-table");
    table
}

// Match the inherited table's activation semantics in both presentations.
fn activate_folder_row(shell: &Rc<CatalogUi>, rows: &Rows<Row>, position: u32, row: Row) {
    match row {
        Row::Folder(_) => crate::shell::shell::shortcuts::open_or_play(
            shell,
            rows.view().and_then(|view| view.row_target(&row)),
            || open_child(shell, rows, &row),
        ),
        Row::Track(_) => {
            if let Some(placement) = crate::shell::shell::shortcuts::track_placement(shell) {
                rows.play(shell, position as usize, placement, false);
            }
        }
        _ => {}
    }
}

fn folder_index_column(
    rows: Rows<Row>,
    playing: crate::widgets::recycled_cells::TrackRowPlayingIndicator,
) -> gtk::ColumnViewColumn {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
            item.set_child(Some(
                &crate::widgets::recycled_cells::track_list_row_index_cell(item),
            ));
        }
    });
    let bind_playing = playing.clone();
    connect_row_bind(&factory, move |item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let Some(cell) = item.child().and_then(|child| {
            child
                .downcast::<crate::widgets::recycled_cells::TrackRowIndexCell>()
                .ok()
        }) else {
            return;
        };
        let text = match crate::widgets::view_model::item_at_from_item::<Row>(item) {
            Some(Row::Track(track)) => {
                bind_playing.bind(cell.upcast_ref(), item.position(), &track.media_uri);
                item.position()
                    .saturating_sub(
                        rows.view().and_then(|view| view.folder_len()).unwrap_or(0) as u32
                    )
                    .saturating_add(1)
                    .to_string()
            }
            _ => {
                bind_playing.unbind(cell.upcast_ref());
                String::new()
            }
        };
        crate::widgets::recycled_cells::set_track_row_index_text(&cell, &text);
    });
    factory.connect_unbind(move |_, item| {
        if let Some(cell) = item
            .downcast_ref::<gtk::ListItem>()
            .and_then(gtk::ListItem::child)
            .and_then(|child| {
                child
                    .downcast::<crate::widgets::recycled_cells::TrackRowIndexCell>()
                    .ok()
            })
        {
            crate::widgets::recycled_cells::set_track_row_index_text(&cell, "");
            playing.unbind(cell.upcast_ref());
        }
    });
    let column = gtk::ColumnViewColumn::new(Some("#"), Some(factory));
    configure_folder_column(
        &column,
        super::columns::track_column_width(LibraryListKey::Folders, LibraryField::RowIndex),
    );
    column
}

fn folder_merged_column(shell: &Rc<CatalogUi>, rows: Rows<Row>) -> gtk::ColumnViewColumn {
    let factory = gtk::SignalListItemFactory::new();
    let setup_shell = Rc::clone(shell);
    let status_rows = rows.clone();
    factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let cell = crate::widgets::recycled_cells::RecycledMergedCell::new(
            setup_shell.route_navigation(),
            &setup_shell.downloads,
            48,
            true,
        );
        cell.subtitle().add_css_class("artist-label");
        cell.subtitle().add_css_class("table-link-label");
        let icon = gtk::Image::from_icon_name("rufin-folders-symbolic");
        icon.set_pixel_size(20);
        icon.set_size_request(32, 32);
        icon.set_valign(gtk::Align::Center);
        icon.set_visible(false);
        cell.prepend(&icon);
        install_folder_cell_menu(&cell, item, &setup_shell, &rows);
        install_folder_cell_activation(&cell, item, &setup_shell, rows.clone());
        item.set_child(Some(&cell));
    });
    let bind_shell = Rc::clone(shell);
    connect_row_bind(&factory, move |item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let Some(row) = crate::widgets::view_model::item_at_from_item::<Row>(item) else {
            return;
        };
        let Some(cell) = crate::widgets::recycled_cells::list_cell::<
            crate::widgets::recycled_cells::RecycledMergedCell,
        >(item) else {
            return;
        };
        let Some(icon) = cell
            .first_child()
            .and_then(|child| child.downcast::<gtk::Image>().ok())
        else {
            return;
        };
        let cover = cell.cover();
        match row {
            Row::Folder(folder) => {
                bind_shell.artwork.clear_artwork_tile(&cover);
                cover.widget().set_visible(false);
                icon.set_visible(true);
                cell.title().set_text(&folder.name);
                if let Some(status) = folder_row_status(&bind_shell, &status_rows, &Row::Folder(folder.clone())) {
                    cell.bind_subtitle(rufin_core::route::detail_links::DetailLinks::text(&status));
                    cell.subtitle().set_visible(true);
                    cell.set_tooltip_text(Some(&status));
                } else {
                    cell.clear_subtitle();
                    cell.set_tooltip_text(None);
                }
                if let Some(downloaded) = cell.downloaded() {
                    downloaded.set_visible(false);
                }
            }
            Row::Track(track) => {
                cell.set_tooltip_text(None);
                icon.set_visible(false);
                cover.widget().set_visible(true);
                bind_shell.artwork.bind_artwork_tile(
                    &cover,
                    crate::widgets::library_fields::opaque_artwork(
                        track.artwork_binding.as_deref(),
                    ),
                    48,
                );
                cell.title().set_text(&track.title);
                cell.bind_subtitle(crate::widgets::library_fields::TrackPresentation::links(
                    &track,
                    LibraryField::Artist,
                ));
                cell.subtitle().set_visible(true);
                if let Some(downloaded) = cell.downloaded() {
                    bind_shell.downloads.bind_download_badge(
                        &downloaded,
                        crate::downloads::media_download_badge(
                            &track.media_uri,
                            track.is_downloaded,
                        ),
                    );
                }
                cell.set_video(track.has_video);
            }
            _ => {}
        }
    });
    let clear_shell = Rc::clone(shell);
    factory.connect_unbind(move |_, item| {
        if let Some(cell) = item.downcast_ref::<gtk::ListItem>().and_then(
            crate::widgets::recycled_cells::list_cell::<
                crate::widgets::recycled_cells::RecycledMergedCell,
            >,
        ) {
            clear_shell.artwork.clear_artwork_tile(&cell.cover());
            cell.cover().widget().set_visible(true);
            cell.title().set_text("");
            cell.clear_subtitle();
            if let Some(downloaded) = cell.downloaded() {
                downloaded.set_visible(false);
            }
        }
    });
    let column = gtk::ColumnViewColumn::new(
        Some(&tr(
            rufin_core::settings::presentation::library_field_title(LibraryField::Title),
        )),
        Some(factory),
    );
    configure_folder_column(
        &column,
        super::columns::track_column_width(LibraryListKey::Folders, LibraryField::TitleMerged),
    );
    column
}

fn folder_column(
    shell: &Rc<CatalogUi>,
    rows: Rows<Row>,
    playing: &crate::widgets::recycled_cells::TrackRowPlayingIndicator,
    field: LibraryField,
) -> gtk::ColumnViewColumn {
    use crate::widgets::library_fields::TrackPresentation;
    let width = super::columns::track_column_width(LibraryListKey::Folders, field);
    match field {
        LibraryField::RowIndex => return folder_index_column(rows, playing.clone()),
        LibraryField::TitleMerged => return folder_merged_column(shell, rows),
        LibraryField::Image => {
            return super::columns::mapped_track_image_column::<Row, _, _>(
                shell,
                rufin_core::settings::presentation::library_field_title(field),
                width,
                |row: &Row| match row {
                    Row::Track(track) => Some(track),
                    _ => None,
                },
                |row| match row {
                    Row::Track(track) => crate::widgets::library_fields::opaque_artwork(
                        track.artwork_binding.as_deref(),
                    ),
                    _ => Default::default(),
                },
            );
        }
        LibraryField::Favorite | LibraryField::Tools => {
            return super::columns::mapped_track_actions_column::<Row, _, _>(
                shell,
                field,
                |row: &Row| match row {
                    Row::Track(track) => Some(track),
                    _ => None,
                },
                |row| match row {
                    Row::Track(track) => Some((track.media_uri.clone(), track.state.favorite)),
                    _ => None,
                },
            );
        }
        _ => {}
    }
    let value_shell = Rc::clone(shell);
    let column = folder_text_column(
        shell,
        rows,
        super::columns::track_column_title(field),
        24,
        !matches!(
            field,
            LibraryField::Title
                | LibraryField::Artist
                | LibraryField::AlbumArtist
                | LibraryField::Album
                | LibraryField::Genre
                | LibraryField::Grouping
        ),
        move |row| match row {
            Row::Folder(folder) => {
                let fields = value_shell
                    .settings
                    .current
                    .borrow()
                    .library_list(LibraryListKey::Folders)
                    .row_fields;
                if folder_name_field(&fields) == Some(field) {
                    folder.name.clone()
                } else {
                    grid::folder_field(&folder, field)
                }
            }
            Row::Track(track) => track.field(field),
            _ => String::new(),
        },
        move |row| match row {
            Row::Track(track) => Some(track.links(field)),
            _ => None,
        },
    );
    configure_folder_column(&column, width);
    column
}

fn folder_name_field(fields: &[LibraryField]) -> Option<LibraryField> {
    [LibraryField::TitleMerged, LibraryField::Title]
        .into_iter()
        .find(|field| fields.contains(field))
        .or_else(|| {
            fields.iter().copied().find(|field| {
                !matches!(
                    field,
                    LibraryField::RowIndex
                        | LibraryField::Image
                        | LibraryField::Favorite
                        | LibraryField::Tools
                )
            })
        })
}

fn folder_text_column(
    shell: &Rc<CatalogUi>,
    rows: Rows<Row>,
    title: &str,
    max_width_chars: i32,
    tabular_numeric: bool,
    value: impl Fn(&Row) -> String + 'static,
    links: impl Fn(&Row) -> Option<rufin_core::route::detail_links::DetailLinks> + 'static,
) -> gtk::ColumnViewColumn {
    let factory = gtk::SignalListItemFactory::new();
    let setup_shell = Rc::clone(shell);
    let status_shell = Rc::downgrade(shell);
    let status_rows = rows.clone();
    factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let cell = crate::widgets::recycled_cells::RecycledTextCell::new();
        cell.enable_links(setup_shell.route_navigation());
        let label = cell.label();
        if tabular_numeric {
            label.add_css_class("tabular-numeric");
        }
        label.set_xalign(0.0);
        label.set_width_request(1);
        label.set_max_width_chars(max_width_chars);
        label.set_hexpand(true);
        label.set_halign(gtk::Align::Fill);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        install_folder_cell_menu(&cell, item, &setup_shell, &rows);
        install_folder_cell_activation(&cell, item, &setup_shell, rows.clone());
        item.set_child(Some(&cell));
    });
    connect_row_bind(&factory, move |item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let Some(row) = crate::widgets::view_model::item_at_from_item::<Row>(item) else {
            return;
        };
        let Some(cell) = crate::widgets::recycled_cells::list_cell::<
            crate::widgets::recycled_cells::RecycledTextCell,
        >(item) else {
            return;
        };
        let status = status_shell.upgrade().and_then(|shell| folder_row_status(&shell, &status_rows, &row));
        cell.set_tooltip_text(status.as_deref());
        let text = value(&row);
        cell.bind_links(
            links(&row)
                .unwrap_or_else(|| rufin_core::route::detail_links::DetailLinks::text(&text)),
        );
    });
    factory.connect_unbind(|_, item| {
        let Some(cell) = item.downcast_ref::<gtk::ListItem>().and_then(
            crate::widgets::recycled_cells::list_cell::<
                crate::widgets::recycled_cells::RecycledTextCell,
            >,
        ) else {
            return;
        };
        cell.set_tooltip_text(None);
        cell.clear();
    });
    gtk::ColumnViewColumn::new(Some(&tr(title)), Some(factory))
}

fn install_folder_cell_activation(
    target: &impl IsA<gtk::Widget>,
    item: &gtk::ListItem,
    shell: &Rc<CatalogUi>,
    rows: Rows<Row>,
) {
    let item = item.downgrade();
    let shell = Rc::clone(shell);
    let click = gtk::GestureClick::new();
    click.set_button(gtk::gdk::BUTTON_PRIMARY);
    click.connect_released(move |_, presses, _, _| {
        if presses != 1 {
            return;
        }
        let Some(item) = item.upgrade() else { return };
        if let Some(row @ Row::Folder(_)) =
            crate::widgets::view_model::item_at_from_item::<Row>(&item)
        {
            open_child(&shell, &rows, &row);
        }
    });
    target.add_controller(click);
}

/// Opens the child folder `row` of `rows`' page, as core names its route.
fn open_child(shell: &CatalogUi, rows: &Rows<Row>, row: &Row) {
    if let Some(route) = rows.view().and_then(|view| view.row_route(row)) {
        shell.open_route(route);
    }
}

/// A folder page row's menu: a track's, or a child folder's, which plays the folder it opens.
fn install_folder_cell_menu(
    target: &impl IsA<gtk::Widget>,
    item: &gtk::ListItem,
    shell: &Rc<CatalogUi>,
    rows: &Rows<Row>,
) {
    let weak = item.downgrade();
    let shell = Rc::downgrade(shell);
    let rows = rows.clone();
    install_context_menu_openers(
        target,
        Rc::new(move |target, position| {
            let (Some(item), Some(shell)) = (weak.upgrade(), shell.upgrade()) else {
                return;
            };
            match crate::widgets::view_model::item_at_from_item::<Row>(&item) {
                Some(Row::Track(track)) => super::collection_context::present_track_context_menu(
                    target,
                    &shell,
                    track,
                    Some(item.position()),
                    position,
                ),
                Some(row @ Row::Folder(_)) => {
                    if let Some(view) = rows.view() {
                        crate::menus::media_menus::present_view_row_menu(
                            target,
                            shell.shell(),
                            &view,
                            row,
                            position,
                        );
                    }
                }
                _ => {}
            }
        }),
    );
}

fn configure_folder_column(column: &gtk::ColumnViewColumn, width: i32) {
    column.set_fixed_width(width);
    column.set_resizable(false);
}

/// One expanded branch only: ancestors are actionable and children are the
/// already-paged rows below. Opening a child changes the route; there is no
/// second model, recursive fetch, or filesystem walk.
fn folder_tree_branch(shell: &Rc<CatalogUi>, path: &[FolderPathItem]) -> gtk::ScrolledWindow {
    let branch = gtk::Box::new(gtk::Orientation::Vertical, 2);
    branch.set_margin_start(10);
    branch.set_margin_end(10);
    let root = folder_path_button(shell, &tr("Folders"), Vec::new(), path.is_empty(), None);
    root.set_halign(gtk::Align::Start);
    branch.append(&root);
    for (index, entry) in path.iter().enumerate() {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        line.set_margin_start(((index + 1).min(8) * 12) as i32);
        let arrow = gtk::Image::from_icon_name("rufin-pan-down-symbolic");
        arrow.set_can_target(false);
        line.append(&arrow);
        let current = index + 1 == path.len();
        let button = folder_path_button(shell, &entry.name, path[..=index].to_vec(), current, Some(&root));
        button.set_halign(gtk::Align::Start);
        line.append(&button);
        branch.append(&line);
    }
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_propagate_natural_height(true);
    scroller.set_max_content_height(160);
    scroller.set_child(Some(&branch));
    scroller
}

fn folder_path_switcher(shell: &Rc<CatalogUi>, path: &[FolderPathItem]) -> gtk::Box {
    let switcher = gtk::Box::new(gtk::Orientation::Horizontal, 3);
    switcher.add_css_class("folder-path-switcher");
    switcher.set_hexpand(true);
    switcher.set_halign(gtk::Align::Fill);
    switcher.set_width_request(1);
    let root = folder_path_button(shell, &tr("Folders"), Vec::new(), path.is_empty(), None);
    switcher.append(&root);
    for (index, entry) in path.iter().enumerate() {
        let destination = path.iter().take(index + 1).cloned().collect::<Vec<_>>();
        let separator = gtk::Image::from_icon_name("rufin-go-next-symbolic");
        separator.add_css_class("folder-path-separator");
        separator.set_pixel_size(16);
        separator.set_valign(gtk::Align::Center);
        separator.set_can_target(false);
        switcher.append(&separator);
        switcher.append(&folder_path_button(
            shell,
            &entry.name,
            destination,
            index + 1 == path.len(),
            Some(&root),
        ));
    }
    switcher
}

fn folder_path_button(
    shell: &Rc<CatalogUi>,
    text: &str,
    path: Vec<FolderPathItem>,
    current: bool,
    group: Option<&gtk::ToggleButton>,
) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    button.add_css_class("flat");
    button.add_css_class("folder-path-segment");
    if let Some(group) = group {
        button.set_group(Some(group));
    }
    button.set_active(current);
    button.set_width_request(1);
    button.set_can_target(!current);
    button.set_focusable(!current);
    let label = gtk::Label::new(Some(text));
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_single_line_mode(true);
    button.set_child(Some(&label));
    button.set_tooltip_text(Some(text));
    let shell = Rc::clone(shell);
    button.connect_clicked(move |_| shell.open_route(Route::Folders { path: path.clone() }));
    button
}

fn folder_empty_view(shell: &Rc<CatalogUi>, message: &str) -> gtk::Widget {
    let view = gtk::Box::new(gtk::Orientation::Vertical, 12);
    view.add_css_class("empty-state");
    view.set_vexpand(true);
    view.set_hexpand(true);
    view.set_valign(gtk::Align::Center);
    view.set_halign(gtk::Align::Center);
    let label = gtk::Label::new(Some(message));
    label.add_css_class("muted");
    view.append(&label);
    let refresh = gtk::Button::with_label(&tr(msgid("Refresh")));
    refresh.add_css_class("pill");
    refresh.set_halign(gtk::Align::Center);
    let shell = Rc::clone(shell);
    refresh.connect_clicked(move |_| shell.replace_current_route_when_ready());
    view.append(&refresh);
    view.upcast()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_folder_grid_distinguishes_empty_and_unmatched_search() {
        assert_eq!(folder_page_child(true, ""), "empty");
        assert_eq!(folder_page_child(true, "  "), "empty");
        assert_eq!(folder_page_child(true, "not found"), "search-empty");
        assert_eq!(folder_page_child(false, "found"), "content");
    }

    #[test]
    fn freequency_folder_navigation_tree_does_not_overwrite_grid_layout() {
        let mut settings = rufin_core::settings::app::Settings::default();
        let entry = settings.library_lists.iter_mut().find(|entry| entry.key == LibraryListKey::Folders).unwrap();
        entry.settings.choose_layout(LibraryLayout::Grid);
        settings.folder_navigation.tree = true;
        assert_eq!(folder_presentation_settings(&settings).layout, LibraryLayout::Row);
        assert_eq!(settings.library_list(LibraryListKey::Folders).layout, LibraryLayout::Grid);
        settings.folder_navigation.tree = false;
        assert_eq!(folder_presentation_settings(&settings).layout, LibraryLayout::Grid);
    }

    #[test]
    fn folder_table_uses_the_complete_route_width() {
        assert_eq!(folder_table_initial_width(900), 880);
        assert_eq!(folder_table_initial_width(8), 1);
    }
}
