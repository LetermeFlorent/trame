#[cfg(test)]
mod tests;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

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
