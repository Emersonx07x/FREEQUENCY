//! Bounded, mounted folder tree. The active path is always visible; other
//! branches are fetched only when expanded, independently of the track table.

use std::{cell::{Cell, RefCell}, collections::BTreeMap, rc::{Rc, Weak}};

use adw::prelude::*;
use library::ReadCancellation;
use localization::{msgid, tr};
use rufin_core::{
    route::{FolderPathItem, Route},
    runtime::SelectedLibrary,
    view::{FOLDER_TREE_PAGE_LIMIT, FolderTreePage},
};

use crate::shell::shell::Shell;

type Key = Vec<String>;
const MAX_NODES: usize = 192;
const MAX_PENDING: usize = 4;
const MAX_EXPANSION_DEPTH: usize = 32;

fn key(path: &[FolderPathItem]) -> Key {
    path.iter().map(|item| item.id.clone()).collect()
}

struct Pending {
    id: u64,
    limit: usize,
    cancel: ReadCancellation,
}

#[derive(Default)]
struct Branch {
    children: Vec<FolderPathItem>,
    next: Option<usize>,
    pending: Option<Pending>,
    error: Option<String>,
}

#[derive(Default)]
struct Expansion {
    branches: BTreeMap<Key, Branch>,
    serial: u64,
}

impl Expansion {
    fn close(&mut self, path: &[String]) {
        self.branches.retain(|key, branch| {
            if key.starts_with(path) {
                if let Some(pending) = &branch.pending { pending.cancel.cancel(); }
                false
            } else { true }
        });
    }

    fn available(&self) -> usize {
        let nodes = self.branches.values().map(|branch| {
            branch.children.len() + branch.pending.as_ref().map_or(0, |pending| pending.limit)
        }).sum::<usize>();
        let pending = self.branches.values().filter(|branch| branch.pending.is_some()).count();
        if pending >= MAX_PENDING { 0 } else { MAX_NODES.saturating_sub(nodes).min(FOLDER_TREE_PAGE_LIMIT) }
    }

    fn begin(&mut self, path: &Key) -> Option<(u64, usize, usize, ReadCancellation)> {
        if path.len() >= MAX_EXPANSION_DEPTH { return None; }
        let limit = self.available();
        if limit == 0 { return None; }
        let branch = self.branches.entry(path.clone()).or_insert_with(|| Branch {
            next: Some(0), ..Branch::default()
        });
        if branch.pending.is_some() { return None; }
        let offset = branch.next?;
        self.serial = self.serial.wrapping_add(1);
        let cancel = ReadCancellation::new();
        branch.error = None;
        branch.pending = Some(Pending { id: self.serial, limit, cancel: cancel.clone() });
        Some((self.serial, offset, limit, cancel))
    }

    fn accept(&mut self, path: &Key, id: u64, result: Result<FolderTreePage, String>) -> bool {
        let Some(branch) = self.branches.get_mut(path) else { return false };
        if !branch.pending.as_ref().is_some_and(|pending| pending.id == id && !pending.cancel.is_cancelled()) {
            return false;
        }
        let limit = branch.pending.take().expect("matching request").limit;
        match result {
            Ok(page) => {
                // Source IDs identify a path, not display names. Avoid cycles,
                // duplicates across pages, and a response larger than its budget.
                for child in page.children.into_iter().take(limit) {
                    if !path.contains(&child.id) && !branch.children.iter().any(|item| item.id == child.id) {
                        branch.children.push(child);
                    }
                }
                let previous = branch.next.unwrap_or_default();
                branch.next = page.next.filter(|next| *next > previous);
            }
            Err(error) => branch.error = Some(error),
        }
        true
    }
}

impl Drop for Expansion {
    fn drop(&mut self) { self.close(&[]); }
}

#[derive(Clone, Eq, PartialEq)]
enum Control {
    Expand(Key),
    Open(Key),
    More(Key),
}

pub(super) struct FolderTree {
    shell: Weak<Shell>,
    selected: Option<SelectedLibrary>,
    active_path: Vec<FolderPathItem>,
    root: gtk::Box,
    expansion: RefCell<Expansion>,
    active: Cell<bool>,
    controls: RefCell<Vec<(Control, gtk::Button)>>,
    notices: RefCell<Option<(bool, Vec<String>, bool)>>,
}

impl FolderTree {
    pub(super) fn new(shell: &Rc<Shell>, path: &[FolderPathItem], selected: Option<SelectedLibrary>)
        -> (gtk::ScrolledWindow, Rc<Self>)
    {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 2);
        root.set_margin_start(10);
        root.set_margin_end(10);
        let tree = Rc::new(Self {
            shell: Rc::downgrade(shell),
            selected,
            active_path: path.to_vec(),
            root: root.clone(),
            expansion: RefCell::new(Expansion::default()),
            active: Cell::new(false),
            controls: RefCell::new(Vec::new()),
            notices: RefCell::new(None),
        });
        tree.render();
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_propagate_natural_height(true);
        scroller.set_max_content_height(240);
        scroller.set_child(Some(&root));
        (scroller, tree)
    }

    fn current(&self, shell: &Shell) -> bool {
        self.selected.is_some() && SelectedLibrary::same(
            self.selected.as_ref(), shell.products.source.selected_library().as_ref(), true,
        )
    }

    pub(super) fn set_active(self: &Rc<Self>, active: bool) {
        if self.active.replace(active) && !active { self.invalidate(); }
    }

    /// Do not leave stale sibling snapshots after a relevant catalog change.
    /// The known active path stays visible and no branch is reread automatically.
    pub(super) fn invalidate(self: &Rc<Self>) {
        if !self.expansion.borrow().branches.is_empty() {
            self.expansion.borrow_mut().close(&[]);
            self.render();
        }
    }

    pub(super) fn source_status(self: &Rc<Self>) {
        let Some(shell) = self.shell.upgrade() else { self.invalidate(); return };
        if !self.current(&shell) { self.invalidate(); return; }
        let configured = shell.source.configured.borrow();
        let unavailable = configured.sources.iter().any(|source|
            Some(&source.id) == configured.selected_source_id.as_ref() && source.unreachable);
        let roots = configured.local_folders.iter().filter(|root| root.unavailable)
            .map(|root| root.root.clone()).collect::<Vec<_>>();
        let refreshing = matches!(&*shell.source.operation.borrow(),
            rufin_core::runtime::source::SourceOperation::Refreshing { source_id, .. }
            if Some(source_id) == configured.selected_source_id.as_ref());
        let next = (unavailable, roots, refreshing);
        let previous = self.notices.replace(Some(next.clone()));
        if let Some(previous) = previous {
            if previous.0 != next.0 || previous.1 != next.1 {
                self.expansion.borrow_mut().close(&[]);
                self.render();
            } else if previous.2 != next.2 {
                self.render();
            }
        }
    }

    fn toggle(self: &Rc<Self>, path: Vec<FolderPathItem>) {
        let id = key(&path);
        if self.expansion.borrow().branches.contains_key(&id) {
            self.expansion.borrow_mut().close(&id);
            self.render();
        } else { self.request(path); }
    }

    fn request(self: &Rc<Self>, path: Vec<FolderPathItem>) {
        let Some(shell) = self.shell.upgrade() else { return };
        if !self.active.get() || !self.current(&shell) { self.invalidate(); return; }
        let Some(selected) = self.selected.clone() else { return };
        let id = key(&path);
        let request = self.expansion.borrow_mut().begin(&id);
        let Some((serial, offset, limit, cancel)) = request else {
            shell.control_feedback.show_feedback_toast(tr(msgid("Collapse another folder to expand more")));
            return;
        };
        self.render();
        let source = shell.products.source.clone();
        let weak = Rc::downgrade(self);
        let task = shell.products.runtime.spawn(async move {
            source.folder_tree_children(&path, &selected, offset, limit, &cancel).await
                .map_err(|error| error.to_string())
        });
        gtk::glib::spawn_future_local(async move {
            let result = match task.await {
                Ok(result) => result,
                Err(error) => Err(error.to_string()),
            };
            let Some(tree) = weak.upgrade() else { return };
            let Some(shell) = tree.shell.upgrade() else { return };
            if !tree.active.get() || !tree.current(&shell) { tree.invalidate(); return; }
            let accepted = tree.expansion.borrow_mut().accept(&id, serial, result);
            if accepted { tree.render(); }
        });
    }

    fn render(self: &Rc<Self>) {
        // Rebuild only the small visible navigation tree on explicit actions
        // or invalidation. Preserve keyboard focus even as paging changes rows.
        let focus = self.controls.borrow().iter().find(|(_, button)| button.has_focus())
            .map(|(key, _)| key.clone());
        self.controls.borrow_mut().clear();
        while let Some(child) = self.root.first_child() { self.root.remove(&child); }
        self.render_node(Vec::new(), &tr("Folders"));
        if let Some(focus) = focus {
            let controls = self.controls.borrow();
            let fallback = match &focus {
                Control::More(id) => Control::Expand(id.clone()),
                _ => focus.clone(),
            };
            if let Some((_, button)) = controls.iter().find(|(key, _)| key == &focus)
                .or_else(|| controls.iter().find(|(key, _)| key == &fallback)) {
                button.grab_focus();
            }
        }
    }

    fn render_node(self: &Rc<Self>, path: Vec<FolderPathItem>, name: &str) {
        let id = key(&path);
        let current = id == key(&self.active_path);
        let spine = path.iter().map(|item| &item.id)
            .eq(self.active_path.iter().take(path.len()).map(|item| &item.id));
        let (expanded, mut children, next, pending, error) = {
            let expansion = self.expansion.borrow();
            match expansion.branches.get(&id) {
                Some(branch) => (true, branch.children.clone(), branch.next, branch.pending.is_some(), branch.error.clone()),
                None => (false, Vec::new(), None, false, None),
            }
        };
        // The mounted active path must remain visible even if a user closes
        // its parent's additional branches or the source is temporarily offline.
        if spine && let Some(child) = self.active_path.get(path.len())
            && !children.iter().any(|entry| entry.id == child.id) {
            children.push(child.clone());
        }
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 3);
        row.set_margin_start((path.len().min(8) * 12) as i32);
        let description = tr(if expanded { msgid("Collapse folder") } else { msgid("Expand folder") });
        let expand = gtk::Button::builder()
            .icon_name(if expanded { "rufin-pan-down-symbolic" } else { "rufin-go-next-symbolic" })
            .tooltip_text(&description).css_classes(["flat"]).build();
        expand.update_property(&[gtk::accessible::Property::Label(&description)]);
        expand.set_sensitive(self.selected.is_some() && path.len() < MAX_EXPANSION_DEPTH);
        let weak = Rc::downgrade(self);
        let destination = path.clone();
        expand.connect_clicked(move |_| {
            if let Some(tree) = weak.upgrade() { tree.toggle(destination.clone()); }
        });
        self.controls.borrow_mut().push((Control::Expand(id.clone()), expand.clone()));
        row.append(&expand);

        let open = gtk::Button::new();
        open.add_css_class("flat");
        if current { open.add_css_class("suggested-action"); }
        let label = gtk::Label::new(Some(name));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_single_line_mode(true);
        label.set_width_chars(1);
        open.set_child(Some(&label));
        open.set_hexpand(true);
        let tooltip = self.shell.upgrade().and_then(|shell| {
            let selected = self.selected.as_ref()?;
            rufin_core::source::folders::folder_status(
                selected, &path,
                if path.is_empty() { rufin_core::source::folders::FolderIndex::Root }
                else { rufin_core::source::folders::FolderIndex::Unknown },
                &shell.source.configured.borrow(), &shell.source.operation.borrow(),
            )
        }).map_or_else(|| name.to_owned(), |status| format!("{name}\n{}", super::folder_status_message(status)));
        open.set_tooltip_text(Some(&tooltip));
        open.set_sensitive(!current && self.selected.is_some());
        let weak = Rc::downgrade(self);
        let destination = path.clone();
        open.connect_clicked(move |_| {
            if let Some(tree) = weak.upgrade()
                && let Some(shell) = tree.shell.upgrade()
                && tree.active.get() && tree.current(&shell) {
                shell.open_route(Route::Folders { path: destination.clone() });
            }
        });
        self.controls.borrow_mut().push((Control::Open(id.clone()), open.clone()));
        row.append(&open);
        self.root.append(&row);

        let no_children = children.is_empty();
        for child in children {
            let mut child_path = path.clone();
            child_path.push(child.clone());
            self.render_node(child_path, &child.name);
        }
        if pending {
            let label = gtk::Label::new(Some(&tr(msgid("Reading subfolders"))));
            label.set_xalign(0.0);
            label.set_margin_start(((path.len() + 1).min(8) * 12) as i32);
            self.root.append(&label);
        } else if expanded && next.is_some() {
            if let Some(error) = &error {
                let label = gtk::Label::new(Some(error));
                label.set_xalign(0.0);
                label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                label.set_margin_start(((path.len() + 1).min(8) * 12) as i32);
                label.set_tooltip_text(Some(error));
                self.root.append(&label);
            }
            let more = gtk::Button::with_label(&tr(if error.is_some() { msgid("Retry") } else { msgid("More") }));
            more.add_css_class("flat");
            more.set_halign(gtk::Align::Start);
            more.set_margin_start(((path.len() + 1).min(8) * 12) as i32);
            more.set_tooltip_text(error.as_deref());
            let weak = Rc::downgrade(self);
            let destination = path.clone();
            more.connect_clicked(move |_| {
                if let Some(tree) = weak.upgrade() { tree.request(destination.clone()); }
            });
            self.controls.borrow_mut().push((Control::More(id), more.clone()));
            self.root.append(&more);
        } else if expanded && no_children {
            let label = gtk::Label::new(Some(&tr(msgid("No subfolders"))));
            label.set_xalign(0.0);
            label.set_margin_start(((path.len() + 1).min(8) * 12) as i32);
            self.root.append(&label);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(id: &str) -> Key { vec![id.to_owned()] }
    fn item(id: &str) -> FolderPathItem { FolderPathItem { id: id.into(), name: id.into() } }

    #[test]
    fn freequency_folder_tree_siblings_expand_and_cancel_independently() {
        let mut state = Expansion::default();
        let (a, _, _, cancel) = state.begin(&path("a")).unwrap();
        let (b, _, _, _) = state.begin(&path("b")).unwrap();
        state.close(&path("a"));
        assert!(cancel.is_cancelled());
        assert!(!state.accept(&path("a"), a, Ok(FolderTreePage { children: vec![item("late")], next: None })));
        assert!(state.accept(&path("b"), b, Ok(FolderTreePage { children: vec![item("child")], next: None })));
        assert_eq!(state.branches[&path("b")].children, vec![item("child")]);
        // Reopening the same branch must not publish an older request.
        let (new, _, _, _) = state.begin(&path("a")).unwrap();
        assert_ne!(a, new);
        assert!(!state.accept(&path("a"), a, Ok(FolderTreePage { children: vec![], next: None })));
    }

    #[test]
    fn freequency_folder_tree_budget_releases_on_collapse_and_retry() {
        let mut state = Expansion::default();
        for index in 0..MAX_NODES / FOLDER_TREE_PAGE_LIMIT {
            let name = format!("branch-{index}");
            let (id, _, limit, _) = state.begin(&path(&name)).unwrap();
            let children = (0..limit).map(|n| item(&format!("{name}-{n}"))).collect();
            assert!(state.accept(&path(&name), id, Ok(FolderTreePage { children, next: None })));
        }
        assert_eq!(state.available(), 0);
        assert!(state.begin(&path("overflow")).is_none());
        state.close(&path("branch-0"));
        let (id, offset, _, _) = state.begin(&path("retry")).unwrap();
        assert_eq!(offset, 0);
        assert!(state.accept(&path("retry"), id, Err("offline".to_owned())));
        assert_eq!(state.begin(&path("retry")).unwrap().1, 0);
    }

    #[test]
    fn freequency_folder_tree_pages_bound_concurrency_and_reject_cycles() {
        let mut state = Expansion::default();
        for name in ["a", "b", "c", "d"] { assert!(state.begin(&path(name)).is_some()); }
        assert!(state.begin(&path("e")).is_none());
        let id = state.branches[&path("a")].pending.as_ref().unwrap().id;
        assert!(state.accept(&path("a"), id, Ok(FolderTreePage {
            children: vec![item("a"), item("child"), item("child")], next: Some(32),
        })));
        let (id, offset, _, _) = state.begin(&path("a")).unwrap();
        assert_eq!(offset, 32);
        assert!(state.accept(&path("a"), id, Ok(FolderTreePage {
            children: vec![item("child"), item("new")], next: Some(32),
        })));
        assert_eq!(state.branches[&path("a")].children, vec![item("child"), item("new")]);
        assert!(state.branches[&path("a")].next.is_none());
        state.close(&[]);
        assert!(state.branches.is_empty());
    }
}
