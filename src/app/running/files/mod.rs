mod document;
mod typing;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use trame::desk::FolderTarget;
use trame::files::home_dir;
use trame::log_error;
use trame::ui::Hit;
use trame::ui::frame::{EditAnchor, EditTarget, FilesListing, file_rows_shown};
use trame::workspace::{FileRow, create_entry, new_entry_path, visible_rows};

use crate::app::running::Running;

#[derive(Default)]
pub(super) struct FileBrowser {
    root: Option<PathBuf>,
    expanded: HashSet<PathBuf>,
    pages: HashMap<PathBuf, usize>,
    rows: Vec<FileRow>,
    first: usize,
}

impl FileBrowser {
    fn reload(&mut self) {
        self.rows = match self.root.as_deref().filter(|root| root.is_dir()) {
            Some(root) => visible_rows(root, &self.expanded, &self.pages),
            None => Vec::new(),
        };
        self.first = self.first.min(self.rows.len().saturating_sub(1));
    }

    fn load_shown(&mut self, shown: usize) {
        let end = self.first.saturating_add(shown).min(self.rows.len());
        let more: Vec<PathBuf> = self.rows[self.first.min(end)..end]
            .iter()
            .filter(|row| row.more)
            .map(|row| row.entry.path.clone())
            .collect();
        if more.is_empty() {
            return;
        }
        for folder in more {
            *self.pages.entry(folder).or_insert(1) += 1;
        }
        self.reload();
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
        if let Some(files) = self.frame.files.as_ref().filter(|f| f.rect.height > 0.0) {
            self.tree
                .load_shown(file_rows_shown(files.rect, &self.metrics));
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
        let Some(row) = self.tree.rows.get(index).filter(|row| !row.more) else {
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

impl Running {
    pub(super) fn tree_folder(&self, hit: Hit) -> Option<PathBuf> {
        let root = self.tree.root.as_ref().filter(|root| root.is_dir())?;
        let row = match hit {
            Hit::FileRow(index) => self.tree.rows.get(index)?,
            Hit::FilesPanel => return Some(root.clone()),
            _ => return None,
        };
        let path = &row.entry.path;
        match row.entry.folder || row.more {
            true => Some(path.clone()),
            false => path.parent().map(Path::to_path_buf),
        }
    }

    pub(super) fn files_target(&self) -> Option<(EditTarget, EditAnchor)> {
        let instance = self.desk.workspace.active_instance()?;
        Some((EditTarget::Instance(instance.id), EditAnchor::Files))
    }

    pub(super) fn create_in_tree(&mut self, folder: &Path, name: &str, dir: bool) -> bool {
        let Some(path) = new_entry_path(folder, name) else {
            return false;
        };
        if let Err(error) = create_entry(&path, dir) {
            log_error!("a new file could not be made: {error}");
            return false;
        }
        let opened = path
            .ancestors()
            .skip(1)
            .take_while(|up| up.starts_with(folder));
        self.tree.expanded.extend(opened.map(Path::to_path_buf));
        self.tree.reload();
        if !dir {
            self.open_document(path);
        }
        true
    }
}
