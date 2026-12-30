//! Read-only catalog facts on the metadata editor's File tab.
use super::Editor;
use adw::prelude::*;
use localization::tr;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

pub(super) struct FilePane {
    host: gtk::Box,
    loaded: Cell<bool>,
    task: RefCell<Option<gtk::glib::JoinHandle<()>>>,
}

impl FilePane {
    pub(super) fn new(host: gtk::Box) -> Self {
        Self {
            host,
            loaded: Cell::new(false),
            task: RefCell::new(None),
        }
    }

    fn clear(&self) {
        while let Some(child) = self.host.first_child() {
            self.host.remove(&child);
        }
    }

    pub(super) fn reset(&self) {
        if let Some(task) = self.task.borrow_mut().take() {
            task.abort();
        }
        self.loaded.set(false);
        self.clear();
    }

    fn message(&self, text: &str) {
        let label = gtk::Label::new(Some(text));
        label.set_wrap(true);
        label.set_xalign(0.0);
        self.host.append(&label);
    }
}

impl Drop for FilePane {
    fn drop(&mut self) {
        if let Some(task) = self.task.get_mut().take() {
            task.abort();
        }
    }
}

pub(super) fn connect(editor: &Rc<Editor>) {
    let weak = Rc::downgrade(editor);
    editor.pages.connect_visible_child_name_notify(move |pages| {
        if pages.visible_child_name().as_deref() == Some("file")
            && let Some(editor) = weak.upgrade()
        {
            activate(&editor);
        }
    });
}

pub(super) fn activate(editor: &Rc<Editor>) {
    if editor.file.loaded.replace(true) {
        return;
    }
    editor.file.clear();
    editor.file.message(&tr("Loading..."));
    let model = editor.model();
    let weak = Rc::downgrade(editor);
    let task = gtk::glib::spawn_future_local(async move {
        let result = model.file_details().await;
        let Some(editor) = weak
            .upgrade()
            .filter(|editor| Arc::ptr_eq(&editor.model(), &model))
        else {
            return;
        };
        editor.file.clear();
        match result {
            Ok(sections) => {
                for section in sections.into_iter().filter(|section| !section.fields.is_empty()) {
                    let group = adw::PreferencesGroup::new();
                    group.set_title(&section.title);
                    for field in section.fields {
                        let resource = "routes/media_detail_field.ui";
                        let builder = crate::ui_resource::builder(resource);
                        crate::objects!(builder, resource, {
                            row: gtk::ListBoxRow, label: gtk::Label, value: gtk::Label,
                        });
                        label.set_text(&field.label);
                        value.set_text(&field.value);
                        group.add(&row);
                    }
                    editor.file.host.append(&group);
                }
                if editor.file.host.first_child().is_none() {
                    editor.file.message(&tr("Unavailable"));
                }
            }
            Err(_) => {
                editor.file.message(&tr("Unavailable"));
                editor.file.loaded.set(false);
            }
        }
    });
    editor.file.task.replace(Some(task));
}
