mod merge;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use merge::{Splice, splices};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FileTree {
    #[serde(
        default,
        rename = "file_tree_open",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub open: bool,
    #[serde(
        default,
        rename = "file_tree_folder",
        skip_serializing_if = "Option::is_none"
    )]
    pub root: Option<PathBuf>,
    #[serde(
        default,
        rename = "file_tree_height",
        skip_serializing_if = "Option::is_none"
    )]
    pub height: Option<f32>,
}

impl FileTree {
    pub fn folder(&self) -> Option<&Path> {
        self.root
            .as_deref()
            .filter(|path| self.open && path.is_dir())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    pub path: PathBuf,
    pub name: String,
    pub folder: bool,
}

pub const MAX_LISTED: usize = 5000;

impl FileEntry {
    pub fn opened(&self) -> Option<&Path> {
        (!self.folder && !self.path.as_os_str().is_empty()).then_some(self.path.as_path())
    }

    fn order(&self) -> (bool, String, &str) {
        (!self.folder, self.name.to_lowercase(), &self.name)
    }

    fn more(count: usize) -> Self {
        Self {
            path: PathBuf::new(),
            name: format!("\u{2026} +{count}"),
            folder: false,
        }
    }
}

pub fn list_folder(folder: &Path) -> io::Result<Vec<FileEntry>> {
    list_capped(folder, MAX_LISTED)
}

pub fn list_capped(folder: &Path, max: usize) -> io::Result<Vec<FileEntry>> {
    let mut entries: Vec<FileEntry> = fs::read_dir(folder)?
        .filter_map(Result::ok)
        .map(|entry| {
            let path = entry.path();
            FileEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                folder: entry
                    .file_type()
                    .is_ok_and(|kind| kind.is_dir() || (kind.is_symlink() && path.is_dir())),
                path,
            }
        })
        .collect();
    entries.sort_by_cached_key(|e| (!e.folder, e.name.to_lowercase(), e.name.clone()));
    if entries.len() > max {
        let hidden = entries.len() - max;
        entries.truncate(max);
        entries.push(FileEntry::more(hidden));
    }
    Ok(entries)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRow {
    pub entry: FileEntry,
    pub depth: usize,
    pub expanded: bool,
    pub more: bool,
}

pub const PAGE: usize = 300;

pub fn visible_rows(
    root: &Path,
    expanded: &HashSet<PathBuf>,
    pages: &HashMap<PathBuf, usize>,
) -> Vec<FileRow> {
    let mut rows = Vec::new();
    push_rows(&mut rows, root, 0, expanded, pages);
    rows
}

fn push_rows(
    rows: &mut Vec<FileRow>,
    folder: &Path,
    depth: usize,
    expanded: &HashSet<PathBuf>,
    pages: &HashMap<PathBuf, usize>,
) {
    let Ok(entries) = list_capped(folder, usize::MAX) else {
        return;
    };
    let shown = PAGE.saturating_mul(pages.get(folder).copied().unwrap_or(1));
    let rest = entries.len().saturating_sub(shown);
    for entry in entries.into_iter().take(shown) {
        let open = entry.folder && expanded.contains(&entry.path);
        let path = entry.path.clone();
        rows.push(FileRow {
            entry,
            depth,
            expanded: open,
            more: false,
        });
        if open {
            push_rows(rows, &path, depth + 1, expanded, pages);
        }
    }
    if rest > 0 {
        let entry = FileEntry {
            path: folder.to_path_buf(),
            name: format!("\u{2026} +{rest}"),
            folder: false,
        };
        rows.push(FileRow {
            entry,
            depth,
            expanded: false,
            more: true,
        });
    }
}

pub fn new_entry_path(folder: &Path, name: &str) -> Option<PathBuf> {
    let name = name.trim().trim_end_matches(['/', '\\']);
    let relative = Path::new(name);
    let plain = relative
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    (!name.is_empty() && plain).then(|| folder.join(relative))
}

pub fn create_entry(path: &Path, folder: bool) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    if folder {
        return fs::create_dir(path);
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map(drop)
}
