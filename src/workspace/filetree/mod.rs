#[cfg(test)]
mod tests;

use std::cmp::Ordering;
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

impl FileEntry {
    pub fn opened(&self) -> Option<&Path> {
        (!self.folder).then_some(self.path.as_path())
    }
}

pub fn list_folder(folder: &Path) -> io::Result<Vec<FileEntry>> {
    let mut entries: Vec<FileEntry> = fs::read_dir(folder)?
        .filter_map(Result::ok)
        .map(|entry| {
            let path = entry.path();
            FileEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                folder: path.is_dir(),
                path,
            }
        })
        .collect();
    entries.sort_by(order);
    Ok(entries)
}

fn order(a: &FileEntry, b: &FileEntry) -> Ordering {
    b.folder
        .cmp(&a.folder)
        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        .then_with(|| a.name.cmp(&b.name))
}
