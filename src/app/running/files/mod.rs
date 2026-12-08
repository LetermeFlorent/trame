mod document;
mod typing;

use std::collections::HashSet;
use std::path::PathBuf;

use trame::desk::FolderTarget;
use trame::files::home_dir;
use trame::ui::frame::{FilesListing, file_rows_shown};
use trame::workspace::{FileRow, visible_rows};

use crate::app::running::Running;

#[derive(Default)]
pub(super) struct FileBrowser {
    root: Option<PathBuf>,
    expanded: HashSet<PathBuf>,
    rows: Vec<FileRow>,
    first: usize,
}

impl FileBrowser {
    fn reload(&mut self) {
        self.rows = match self.root.as_deref().filter(|root| root.is_dir()) {
            Some(root) => visible_rows(root, &self.expanded),
            None => Vec::new(),
        };
        self.first = self.first.min(self.rows.len().saturating_sub(1));
    }
}

impl Running {
    pub(super) fn place_files(&mut self) {
        let root = &self.desk.workspace.file_tree.root;
        if self.tree.root != *root {
            self.tree = FileBrowser {
                root: root.clone(),
                ..FileBrowser::default()
            };
            self.tree.reload();
        }
        let listing = FilesListing {
            strings: self.desk.strings,
            folder: self.tree.root.as_deref(),
            rows: &self.tree.rows,
            first: self.tree.first,
        };
        self.frame.place_files(&mut self.text, &listing);
    }

    pub(super) fn toggle_files(&mut self) {
        let tree = &mut self.desk.workspace.file_tree;
        tree.open = !tree.open;
        if tree.open {
            self.tree.reload();
        }
    }

    pub(super) fn pick_tree_folder(&self) {
        let start = self.desk.workspace.file_tree.root.clone().or_else(home_dir);
        self.ask_folder(FolderTarget::FileTree, start);
    }

    pub(super) fn file_row(&mut self, index: usize) {
        let Some(row) = self.tree.rows.get(index) else {
            return;
        };
        let path = row.entry.path.clone();
        if !row.entry.folder {
            return self.open_document(path);
        }
        if !self.tree.expanded.remove(&path) {
            self.tree.expanded.insert(path);
        }
        self.tree.reload();
    }

    pub(super) fn scroll_files(&mut self, lines: isize) -> bool {
        let point = self.pointer.position;
        let Some(files) = self.frame.files.as_ref() else {
            return false;
        };
        if !point.is_some_and(|point| files.rect.contains(point)) {
            return false;
        }
        let shown = file_rows_shown(files.rect, &self.metrics);
        let last = self.tree.rows.len().saturating_sub(shown);
        self.tree.first = self.tree.first.saturating_add_signed(-lines).min(last);
        self.changed();
        true
    }
}
