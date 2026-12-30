//! Original target identity, shared across the editor's pages.
use super::Editor;
use crate::widgets::artwork::ArtworkTile;
use adw::prelude::*;
use localization::{tr, trn_with};
use sources::{MetadataField, SourceEntityKind};
use std::{cell::RefCell, rc::Rc, sync::Arc};

pub(super) struct TargetHeader {
    cover: ArtworkTile,
    title: gtk::Label,
    subtitle: gtk::Label,
    format: gtk::Label,
    format_task: RefCell<Option<gtk::glib::JoinHandle<()>>>,
}

fn label(class: &str) -> gtk::Label {
    let label = gtk::Label::new(None);
    label.set_xalign(0.0);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_width_chars(1);
    label.add_css_class(class);
    label
}

fn set_label(label: &gtk::Label, value: &str) {
    label.set_text(value);
    label.set_tooltip_text((!value.is_empty()).then_some(value));
    label.set_visible(!value.is_empty());
}

impl TargetHeader {
    pub(super) fn new(host: &gtk::Box) -> Self {
        let cover = ArtworkTile::new(64);
        let widget = cover.widget();
        widget.set_halign(gtk::Align::Start);
        widget.set_valign(gtk::Align::Center);
        widget.set_hexpand(false);
        widget.set_vexpand(false);
        host.append(&widget);
        let column = gtk::Box::new(gtk::Orientation::Vertical, 2);
        column.set_hexpand(true);
        column.set_valign(gtk::Align::Center);
        let title = label("title-3");
        let subtitle = label("dim-label");
        let format = label("dim-label");
        for label in [&title, &subtitle, &format] {
            column.append(label);
        }
        host.append(&column);
        Self {
            cover,
            title,
            subtitle,
            format,
            format_task: RefCell::new(None),
        }
    }

    pub(super) fn show_artwork(&self, texture: gtk::gdk::Texture) {
        let generation = self.cover.bind_missing();
        self.cover.set_texture_if_current(generation, texture);
    }

    fn cancel_format(&self) {
        if let Some(task) = self.format_task.borrow_mut().take() {
            task.abort();
        }
    }
}

impl Drop for TargetHeader {
    fn drop(&mut self) {
        self.cancel_format();
    }
}

fn original<'a>(fields: &'a [MetadataField], key: &str) -> &'a str {
    fields
        .iter()
        .find(|field| field.key == key && !field.mixed)
        .map(|field| field.value.trim())
        .unwrap_or_default()
}

fn subtitle(artist: &str, album: &str) -> String {
    match (artist.is_empty(), album.is_empty() || artist == album) {
        (false, false) => format!("{artist} · {album}"),
        (false, true) => artist.to_string(),
        (true, false) => album.to_string(),
        (true, true) => String::new(),
    }
}

pub(super) fn refresh(editor: &Rc<Editor>) {
    editor.identity.cancel_format();
    editor.identity.cover.bind_missing();
    set_label(&editor.identity.format, "");
    let model = editor.model();
    let count = model.snapshot().selected_count;
    let kind = model.draft.kind;
    let fields = &model.draft.fields;
    let title = original(fields, "title");
    let artist = original(fields, "artist");
    let album = original(fields, "album");
    let album_artist = original(fields, "album_artist");
    let (title, subtitle) = if count > 1 {
        (
            trn_with(
                "{count} track",
                "{count} tracks",
                count,
                &[("count", &count.to_string())],
            ),
            subtitle(artist, album),
        )
    } else {
        let title = if title.is_empty() {
            tr("Untitled")
        } else {
            title.to_string()
        };
        let subtitle = match kind {
            SourceEntityKind::Track => subtitle(artist, album),
            SourceEntityKind::Album => {
                (if artist.is_empty() { album_artist } else { artist }).to_string()
            }
            SourceEntityKind::Artist => String::new(),
        };
        (title, subtitle)
    };
    set_label(&editor.identity.title, &title);
    set_label(&editor.identity.subtitle, &subtitle);
    if count != 1 || kind != SourceEntityKind::Track {
        return;
    }
    let weak = Rc::downgrade(editor);
    let task = gtk::glib::spawn_future_local(async move {
        let format = model.selected_track_format().await.ok().flatten();
        let Some(editor) = weak
            .upgrade()
            .filter(|editor| Arc::ptr_eq(&editor.model(), &model))
        else {
            return;
        };
        set_label(&editor.identity.format, format.as_deref().unwrap_or_default());
    });
    editor.identity.format_task.replace(Some(task));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_metadata_identity_omits_missing_and_duplicate_context() {
        assert_eq!(subtitle("Artist", "Album"), "Artist · Album");
        assert_eq!(subtitle("Artist", ""), "Artist");
        assert_eq!(subtitle("", "Album"), "Album");
        assert_eq!(subtitle("Same", "Same"), "Same");
        assert_eq!(subtitle("", ""), "");
    }
}
