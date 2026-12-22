//! FREEQUENCY discography classification: a preference independent of audio tags.
use std::rc::Rc;

use adw::prelude::*;
use library::{AlbumRow, DiscographyCategory};
use localization::{msgid, tr};
use rufin_core::settings::presentation::discography_category_title;

use crate::shell::shell::Shell;

pub(crate) fn choose(shell: &Rc<Shell>, album: &AlbumRow) {
    let automatic = DiscographyCategory::automatic(album.release_class);
    let mut names = vec![format!(
        "{} — {}",
        tr("Automatic"),
        tr(discography_category_title(automatic)),
    )];
    names.extend(DiscographyCategory::ALL.map(|category| tr(discography_category_title(category))));
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let choice = gtk::DropDown::from_strings(&names);
    let uri = album.media_uri.clone();
    let previous = shell.settings.current.borrow().freequency_album_categories.get(&uri).copied();
    choice.set_selected(previous.map_or(0, |category| category.index() as u32 + 1));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let title = gtk::Label::new(Some(&album.title));
    title.set_wrap(true);
    title.add_css_class("heading");
    content.append(&title);
    content.append(&choice);

    let dialog = adw::AlertDialog::builder()
        .heading(tr("Classify release"))
        .body(tr("Only the discography changes. Audio files are not modified. Albums without a release type use the studio category automatically."))
        .extra_child(&content)
        .build();
    dialog.add_response("cancel", &tr("Cancel"));
    dialog.add_response("save", &tr("Save"));
    dialog.set_default_response(Some("save"));
    dialog.set_close_response("cancel");
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    let weak = Rc::downgrade(shell);
    dialog.choose(
        Some(&shell.chrome.window),
        None::<&gtk::gio::Cancellable>,
        move |response| {
            if response.as_str() != "save" {
                return;
            }
            let Some(shell) = weak.upgrade() else { return };
            let category = choice.selected().checked_sub(1)
                .and_then(|index| DiscographyCategory::ALL.get(index as usize).copied());
            if category == previous {
                return;
            }
            if shell.settings.update_app_settings("FREEQUENCY discography category", |settings| {
                settings.set_discography_category(&uri, category)
            }).is_some() {
                shell.refresh_mounted_catalog();
            } else {
                shell.control_feedback.show_feedback_toast(
                    tr(msgid("Could not save release category")),
                );
            }
        },
    );
}
