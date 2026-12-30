//! The physical-folder grid is a presentation of the same paged folder view.
//! It never walks the filesystem or treats unindexed rows as indexed metadata.
use std::{cell::RefCell, rc::Rc};

use adw::prelude::*;
use gtk::subclass::prelude::ObjectSubclassIsExt;
use library::{FolderRow, Row};
use rufin_core::route::detail_links::DetailLinks;

use crate::library::{CatalogUi, LibraryField};
use crate::library::cards::CollectionGridCoverView;
use crate::library::grid_cells::{
    CollectionGridCardCell, CollectionGridProjection, ReusableCollectionGridCell,
    collection_grid, install_cover_open, install_grid_context, install_grid_play_checked,
};
use crate::widgets::artwork::ArtworkTile;
use crate::widgets::library_fields::{
    COLLECTION_GRID_MAX_CARD_WIDTH, TrackPresentation, opaque_artwork,
};
use crate::widgets::view_model::Rows;

pub(super) fn folder_grid(
    shell: &Rc<CatalogUi>,
    rows: Rows<Row>,
    selection: gtk::SingleSelection,
    fields: &[LibraryField],
) -> CollectionGridProjection {
    let cell_shell = Rc::clone(shell);
    let cell_rows = rows.clone();
    let activate_shell = Rc::downgrade(shell);
    collection_grid(
        rows.list_model(),
        Some(selection.upcast()),
        fields,
        move |fields| FolderGridCell::new(
            &cell_shell,
            cell_rows.clone(), fields,
        ),
        move |position, row| {
            if let Some(shell) = activate_shell.upgrade() {
                super::activate_folder_row(&shell, &rows, position, row);
            }
        },
    )
}

/// Totals for cached rows are catalog-derived; live listing rows deliberately
/// have no totals. Zero duration also cannot establish a playable duration.
pub(super) fn folder_field(folder: &FolderRow, field: LibraryField) -> String {
    if folder.folder_key.is_none() {
        return String::new();
    }
    match field {
        LibraryField::SongCount => localization::track_count_text(folder.summary.track_count.max(0) as u64),
        LibraryField::Duration if folder.summary.duration_millis > 0 => {
            let seconds = (folder.summary.duration_millis / 1000).clamp(0, u32::MAX as i64) as u32;
            rufin_core::settings::presentation::format_duration_units(seconds)
        }
        _ => String::new(),
    }
}

fn row_title(row: &Row) -> &str {
    match row {
        Row::Folder(folder) => &folder.name,
        Row::Track(track) => &track.title,
        _ => "",
    }
}

fn row_field(row: &Row, field: LibraryField) -> DetailLinks {
    match row {
        Row::Folder(folder) => DetailLinks::text(&folder_field(folder, field)),
        Row::Track(track) => track.links(field),
        _ => DetailLinks::text(""),
    }
}

type BoundRow = (u32, Row);

// A recycled card must still represent the ready row when its action runs.
fn ready_row(rows: &Rows<Row>, bound: &BoundRow) -> bool {
    rows.ready(bound.0 as usize).is_some_and(|row| row.as_ref() == &bound.1)
}

struct FolderGridCell {
    body: CollectionGridCardCell,
    shell: std::rc::Weak<CatalogUi>,
    rows: Rows<Row>,
    cover: ArtworkTile,
    fallback: gtk::Image,
    status: gtk::Label,
    current: Rc<RefCell<Option<BoundRow>>>,
}

impl FolderGridCell {
    fn new(shell: &Rc<CatalogUi>, rows: Rows<Row>, fields: &[LibraryField]) -> Self {
        let current = Rc::new(RefCell::new(None::<BoundRow>));
        let controls = CollectionGridCoverView::without_marks(localization::msgid("Play"));
        let cover = ArtworkTile::new_elastic_square();
        cover.keep_square();
        let fallback = gtk::Image::from_icon_name("rufin-folder-music-symbolic");
        fallback.set_pixel_size(48);
        fallback.set_halign(gtk::Align::Center);
        fallback.set_valign(gtk::Align::Center);
        fallback.set_can_target(false);
        cover.area.set_child(Some(&fallback));
        let weak_fallback = fallback.downgrade();
        cover.connect_static_texture_state(Rc::new(move |texture| {
            if let Some(fallback) = weak_fallback.upgrade() {
                fallback.set_visible(texture.is_none());
            }
        }));
        controls.set_cover(&cover.slot());
        let body = CollectionGridCardCell::new(shell, fields, &controls);
        let status = gtk::Label::new(None);
        status.add_css_class("caption");
        status.set_xalign(0.0);
        status.set_ellipsize(gtk::pango::EllipsizeMode::End);
        status.set_visible(false);
        body.card.append(&status);
        let menu_rows = rows.clone();
        install_grid_context(
            shell, &current, &controls.menu(), &controls.imp().overlay.get(), &body.card,
            move |target, shell, bound, point| {
                if !ready_row(&menu_rows, &bound) { return; }
                match bound.1 {
                    Row::Track(track) => super::super::collection_context::present_track_context_menu(
                        target, shell, track, Some(bound.0), point,
                    ),
                    row @ Row::Folder(_) => {
                        if let Some(view) = menu_rows.view() {
                            crate::menus::media_menus::present_view_row_menu(
                                target, shell.shell(), &view, row, point,
                            );
                        }
                    }
                    _ => {}
                }
            },
        );
        let play_rows = rows.clone();
        let guard_rows = rows.clone();
        install_grid_play_checked(
            shell, &current, &body.card,
            [controls.controls().play.clone(), controls.controls().play_next.clone(), controls.controls().play_last.clone()],
            move |bound| ready_row(&guard_rows, bound),
            move |shell, bound, placement| {
                play_rows.play(shell, bound.0 as usize, placement, false);
            },
        );
        let open_rows = rows.clone();
        install_cover_open(shell, &controls, &current, move |bound| {
            if !ready_row(&open_rows, bound) || !matches!(&bound.1, Row::Folder(_)) {
                return None;
            }
            open_rows.view()?.row_route(&bound.1)
        });
        Self { body, shell: Rc::downgrade(shell), rows, cover, fallback, status, current }
    }
}

impl ReusableCollectionGridCell<Row> for FolderGridCell {
    fn widget(&self) -> gtk::Widget {
        self.body.widget()
    }

    fn bind(&self, position: u32, row: Row) {
        let Some(shell) = self.shell.upgrade() else { return; };
        let (artwork, folder) = match &row {
            Row::Folder(folder) => (folder.artwork_binding.as_deref(), true),
            Row::Track(track) => (track.artwork_binding.as_deref(), false),
            _ => (None, false),
        };
        self.fallback.set_icon_name(Some(if folder {
            "rufin-folder-music-symbolic"
        } else {
            "rufin-audio-x-generic-symbolic"
        }));
        self.body.set_folder(folder);
        shell.artwork.bind_artwork_tile(
            &self.cover, opaque_artwork(artwork), COLLECTION_GRID_MAX_CARD_WIDTH,
        );
        self.body.bind(row_title(&row), |field| row_field(&row, field));
        let status = super::folder_row_status(&shell, &self.rows, &row);
        self.status.set_text(status.as_deref().unwrap_or(""));
        self.status.set_tooltip_text(status.as_deref());
        self.status.set_visible(status.is_some());
        self.body.bind_playing_target(&shell, self.rows.view().and_then(|view| view.row_target(&row)));
        self.current.replace(Some((position, row)));
    }

    fn clear(&self) {
        self.current.take();
        self.status.set_text("");
        self.status.set_tooltip_text(None);
        self.status.set_visible(false);
        if let Some(shell) = self.shell.upgrade() {
            shell.artwork.clear_artwork_tile(&self.cover);
        }
        self.body.set_folder(false);
        self.body.clear();
    }

    fn set_ready(&self, ready: bool) {
        self.body.set_ready(ready);
        self.status.set_visible(ready && !self.status.text().is_empty());
    }

    fn apply_fields(&self, fields: &[LibraryField]) {
        let Some(shell) = self.shell.upgrade() else { return; };
        self.body.replace_fields(&shell, fields);
        if let Some((_, row)) = self.current.borrow().as_ref() {
            self.body.bind(row_title(row), |field| row_field(row, field));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_folder_grid_live_rows_do_not_invent_counts_or_duration() {
        let folder = FolderRow {
            folder_key: None,
            object_id: "live".into(),
            name: "Music".into(),
            summary: library::CollectionSummary { track_count: 7, duration_millis: 12345, ..Default::default() },
            artwork_binding: None,
        };
        for field in [LibraryField::SongCount, LibraryField::Duration, LibraryField::Format] {
            assert!(folder_field(&folder, field).is_empty());
        }
    }

    #[test]
    fn freequency_folder_grid_indexed_totals_only_use_known_fields() {
        let mut folder = FolderRow {
            folder_key: Some(library::FolderKey::from_raw(1)),
            object_id: "indexed".into(),
            name: "Music".into(),
            summary: library::CollectionSummary { track_count: 2, duration_millis: 62_000, ..Default::default() },
            artwork_binding: None,
        };
        assert!(!folder_field(&folder, LibraryField::SongCount).is_empty());
        assert_eq!(folder_field(&folder, LibraryField::Duration), "1m 2s");
        assert!(folder_field(&folder, LibraryField::Format).is_empty());
        folder.summary.duration_millis = 0;
        assert!(folder_field(&folder, LibraryField::Duration).is_empty());
    }

}
