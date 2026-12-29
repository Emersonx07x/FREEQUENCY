//! Native, explicit artist-image search. Never writes tags or opens a browser.
use crate::shell::shell::Shell;
use adw::prelude::*;
use gtk::glib;
use rufin_core::metadata::{self, ArtworkQuery, ArtworkResult};
use std::cell::{Cell, RefCell};
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;

type Results = Rc<RefCell<Vec<(ArtworkResult, gtk::Picture)>>>;

pub(crate) fn open(shell: &Rc<Shell>, uri: &str, album_artist: bool, artist: &str) {
    if !shell.settings.current.borrow().allows_external_metadata_lookup() {
        shell.control_feedback.show_feedback_toast(localization::tr("Enable external metadata lookup and leave private/offline mode to search images."));
        return;
    }

    let dialog = adw::Dialog::builder()
        .title(localization::tr("Search images on the web"))
        .content_width(820).content_height(600).build();
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    let search_bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let query = gtk::SearchEntry::new();
    query.set_hexpand(true);
    query.set_text(artist);
    let search = gtk::Button::with_label(&localization::tr("Search"));
    search_bar.append(&query);
    search_bar.append(&search);
    content.append(&search_bar);
    let note = gtk::Label::new(Some("Wikimedia Commons"));
    note.set_xalign(0.0);
    note.add_css_class("dim-label");
    content.append(&note);
    let body = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let grid = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::Single)
        .activate_on_single_click(true).max_children_per_line(3)
        .min_children_per_line(2).row_spacing(8).column_spacing(8).build();
    let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true).hexpand(true).child(&grid).build();
    body.append(&scroll);
    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 8);
    sidebar.set_size_request(220, -1);
    let preview = gtk::Picture::builder().content_fit(gtk::ContentFit::Contain)
        .can_shrink(true).width_request(220).height_request(280).build();
    sidebar.append(&preview);
    let selected_label = gtk::Label::new(None);
    selected_label.set_wrap(true);
    selected_label.set_max_width_chars(25);
    sidebar.append(&selected_label);
    let apply = gtk::Button::with_label(&localization::tr("Use artist image"));
    apply.set_sensitive(false);
    apply.add_css_class("suggested-action");
    sidebar.append(&apply);
    body.append(&sidebar);
    content.append(&body);
    let status = gtk::Label::new(None);
    status.set_xalign(0.0);
    status.set_wrap(true);
    content.append(&status);
    toolbar.set_content(Some(&content));
    dialog.set_child(Some(&toolbar));

    let generation = Rc::new(Cell::new(0u64));
    let results: Results = Rc::new(RefCell::new(Vec::new()));
    let selected: Rc<RefCell<Option<ArtworkResult>>> = Rc::new(RefCell::new(None));
    let alive = Rc::new(Cell::new(true));
    dialog.connect_closed({
        let alive = Rc::clone(&alive);
        let generation = Rc::clone(&generation);
        move |_| {
            alive.set(false);
            generation.set(generation.get().wrapping_add(1));
        }
    });
    grid.connect_child_activated({
        let results = Rc::clone(&results);
        let selected = Rc::clone(&selected);
        let preview = preview.clone();
        let selected_label = selected_label.clone();
        let apply = apply.clone();
        move |_, child| {
            let borrowed = results.borrow();
            let Some((result, picture)) = borrowed.get(child.index() as usize) else { return };
            preview.set_paintable(picture.paintable().as_ref());
            selected_label.set_label(&result.detail);
            selected_label.set_tooltip_text(Some(&result.source_url));
            selected.replace(Some(result.clone()));
            apply.set_sensitive(true);
        }
    });
    let weak_shell = Rc::downgrade(shell);
    let start_search = {
        let query = query.clone();
        let grid = grid.clone();
        let status = status.clone();
        let results = Rc::clone(&results);
        let selected = Rc::clone(&selected);
        let generation = Rc::clone(&generation);
        let alive = Rc::clone(&alive);
        let preview = preview.clone();
        let selected_label = selected_label.clone();
        let apply = apply.clone();
        let weak_shell = weak_shell.clone();
        move |_: &gtk::Button| {
            if !alive.get() { return; }
            let Some(shell) = weak_shell.upgrade() else { return };
            if !shell.settings.current.borrow().allows_external_metadata_lookup() {
                status.set_label(&localization::tr("Enable external metadata lookup and leave private/offline mode to search images."));
                return;
            }
            let term = query.text().trim().to_owned();
            if term.is_empty() { return; }
            let sequence = generation.get().wrapping_add(1);
            generation.set(sequence);
            grid.remove_all();
            results.borrow_mut().clear();
            selected.borrow_mut().take();
            preview.set_paintable(None::<&gtk::gdk::Paintable>);
            selected_label.set_label("");
            apply.set_sensitive(false);
            status.set_label(&localization::tr("Searching..."));
            let source = shell.products.source.clone();
            let grid = grid.clone();
            let status = status.clone();
            let generation = Rc::clone(&generation);
            let results = Rc::clone(&results);
            let selected = Rc::clone(&selected);
            let preview = preview.clone();
            glib::spawn_future_local(async move {
                let response = metadata::search_artwork(&source, ArtworkQuery::ArtistWeb { query: term }).recv().await;
                if generation.get() != sequence { return; }
                let Ok(Ok(found)) = response else {
                    status.set_label(&localization::tr("Search is unavailable"));
                    return;
                };
                if found.is_empty() {
                    status.set_label(&localization::tr("No results"));
                    return;
                }
                status.set_label("");
                let mut thumbnails = Vec::new();
                for result in found {
                    let tile = gtk::Box::new(gtk::Orientation::Vertical, 4);
                    tile.add_css_class("card");
                    let picture = gtk::Picture::builder().content_fit(gtk::ContentFit::Cover)
                        .can_shrink(true).width_request(108).height_request(120).build();
                    tile.append(&picture);
                    let label = gtk::Label::new(Some(&result.title));
                    label.set_max_width_chars(16);
                    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                    tile.append(&label);
                    tile.set_tooltip_text(Some(&format!("{}\n{}", result.detail, result.source_url)));
                    grid.insert(&tile, -1);
                    thumbnails.push((picture.clone(), result.thumbnail_url.clone(), result.image_url.clone()));
                    results.borrow_mut().push((result, picture));
                }
                for (picture, url, original) in thumbnails {
                    if generation.get() != sequence { return; }
                    let Ok(Ok(image)) = metadata::download_artwork(&source, url).recv().await else { continue };
                    let texture = crate::widgets::artwork::texture_from_image(image, 320).await;
                    if generation.get() != sequence { return; }
                    if let Ok(texture) = texture {
                        picture.set_paintable(Some(&texture));
                        if selected.borrow().as_ref().is_some_and(|result| result.image_url == original) {
                            preview.set_paintable(Some(&texture));
                        }
                    }
                }
            });
        }
    };
    search.connect_clicked(start_search);
    query.connect_activate({
        let search = search.downgrade();
        move |_| {
            if let Some(search) = search.upgrade() { search.emit_clicked(); }
        }
    });

    let identity = super::artist_photo::key(uri, album_artist);
    let weak_dialog = dialog.downgrade();
    apply.connect_clicked({
        let selected = Rc::clone(&selected);
        let generation = Rc::clone(&generation);
        let alive = Rc::clone(&alive);
        let status = status.clone();
        let search = search.downgrade();
        let query = query.downgrade();
        let grid = grid.downgrade();
        let weak_shell = weak_shell.clone();
        move |button| {
            let Some(result) = selected.borrow().clone() else { return };
            let Some(shell) = weak_shell.upgrade() else { return };
            let (Some(search), Some(query), Some(grid)) =
                (search.upgrade(), query.upgrade(), grid.upgrade()) else { return };
            if !shell.settings.current.borrow().allows_external_metadata_lookup() {
                status.set_label(&localization::tr("Enable external metadata lookup and leave private/offline mode to search images."));
                return;
            }
            // Freeze selection and invalidate any remaining thumbnail work while applying.
            generation.set(generation.get().wrapping_add(1));
            button.set_sensitive(false);
            search.set_sensitive(false);
            query.set_sensitive(false);
            grid.set_sensitive(false);
            status.set_label(&localization::tr("Downloading"));
            let source = shell.products.source.clone();
            let weak_shell = weak_shell.clone();
            let weak_dialog = weak_dialog.clone();
            let alive = Rc::clone(&alive);
            let status = status.clone();
            let search = search.clone();
            let query = query.clone();
            let grid = grid.clone();
            let button = button.clone();
            let identity = identity.clone();
            glib::spawn_future_local(async move {
                let result = match metadata::download_artwork(&source, result.image_url).recv().await {
                    Ok(Ok(image)) if alive.get() => {
                        gtk::gio::spawn_blocking(move || save_image(&image.bytes, image.content_type.as_deref())).await
                            .unwrap_or_else(|_| Err("Image storage task failed".into()))
                    }
                    _ => Err("Artwork download failed".into()),
                };
                if let Ok(path) = result {
                    if let Some(shell) = weak_shell.upgrade().filter(|_| alive.get()) {
                        let value = path.to_string_lossy().into_owned();
                        let saved = shell.settings.update_app_settings("FREEQUENCY web artist photo", |settings| {
                            settings.appearance.remember_artist_gallery(&identity);
                            settings.appearance.freequency_artist_images.insert(identity.clone(), value.clone());
                            settings.appearance.remember_artist_gallery(&identity);
                            true
                        });
                        if saved.is_some() {
                            shell.player_ui.reload_freequency_artist();
                            shell.refresh_mounted_catalog();
                            if let Some(dialog) = weak_dialog.upgrade() { dialog.close(); }
                            return;
                        }
                    }
                    // No new reference was persisted; discard this private download.
                    let _ = std::fs::remove_file(path);
                }
                if alive.get() {
                    status.set_label(&localization::tr("Could not save artist image"));
                    button.set_sensitive(true);
                    search.set_sensitive(true);
                    query.set_sensitive(true);
                    grid.set_sensitive(true);
                }
            });
        }
    });
    dialog.present(Some(&shell.chrome.window));
    if !artist.trim().is_empty() { search.emit_clicked(); }
}

fn save_image(bytes: &[u8], content_type: Option<&str>) -> Result<PathBuf, String> {
    let suffix = match content_type {
        Some("image/jpeg") => ".jpg",
        Some("image/png") => ".png",
        Some("image/webp") => ".webp",
        _ => return Err("Unsupported artist image format".into()),
    };
    let directory = rufin_core::paths::roots().data_dir().join("artist-images");
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let mut file = tempfile::Builder::new().prefix("portrait-").suffix(suffix).tempfile_in(directory)
        .map_err(|error| error.to_string())?;
    file.write_all(bytes).map_err(|error| error.to_string())?;
    let (_, path) = file.keep().map_err(|error| error.to_string())?;
    Ok(path)
}
