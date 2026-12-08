use std::fs;
use std::path::PathBuf;

use std::collections::HashSet;

use super::{FileEntry, FileTree, list_folder, visible_rows};
use crate::preferences::Preferences;
use crate::workspace::{TabSnapshot, Workspace};

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("trame-filetree-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn listing_puts_folders_first_then_names_without_case() {
    let root = scratch("order");
    fs::create_dir(root.join("zeta")).unwrap();
    fs::create_dir(root.join("Alpha")).unwrap();
    fs::write(root.join("b.txt"), "").unwrap();
    fs::write(root.join("A.md"), "").unwrap();
    let listed: Vec<(String, bool)> = list_folder(&root)
        .unwrap()
        .into_iter()
        .map(|e| (e.name, e.folder))
        .collect();
    fs::remove_dir_all(&root).unwrap();
    let expected = [
        ("Alpha", true),
        ("zeta", true),
        ("A.md", false),
        ("b.txt", false),
    ];
    let expected: Vec<(String, bool)> = expected.iter().map(|(n, f)| (n.to_string(), *f)).collect();
    assert_eq!(listed, expected);
}

#[test]
fn listing_stays_one_level_deep() {
    let root = scratch("lazy");
    fs::create_dir_all(root.join("outer/inner")).unwrap();
    let listed = list_folder(&root).unwrap();
    fs::remove_dir_all(&root).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].path, root.join("outer"));
}

#[test]
fn missing_folder_lists_as_error() {
    assert!(list_folder(&scratch("gone").join("nothing")).is_err());
}

#[test]
fn only_files_reach_the_open_hook() {
    let file = FileEntry {
        path: PathBuf::from("/w/a.rs"),
        name: "a.rs".to_owned(),
        folder: false,
    };
    let folder = FileEntry {
        folder: true,
        ..file.clone()
    };
    assert_eq!(file.opened(), Some(file.path.as_path()));
    assert_eq!(folder.opened(), None);
}

#[test]
fn snapshot_keeps_the_tree_folder() {
    let mut workspace = Workspace::new();
    workspace.file_tree = FileTree {
        open: true,
        root: Some(PathBuf::from("/w/project")),
        height: Some(180.0),
    };
    let describe = |_| TabSnapshot::default();
    let snapshot = workspace.snapshot(Preferences::default(), &describe);
    assert_eq!(snapshot.file_tree, workspace.file_tree);
    let json = serde_json::to_value(&snapshot.file_tree).unwrap();
    assert_eq!(json["file_tree_folder"], "/w/project");
    assert_eq!(json["file_tree_open"], true);
    assert_eq!(json["file_tree_height"], 180.0);
    let back: FileTree = serde_json::from_value(json).unwrap();
    assert_eq!(back, workspace.file_tree);
}

#[test]
fn older_sessions_load_with_a_closed_empty_tree() {
    let back: FileTree = serde_json::from_str("{}").unwrap();
    assert_eq!(back, FileTree::default());
}

#[test]
fn visible_rows_open_only_expanded_folders() {
    let root = scratch("rows");
    fs::create_dir_all(root.join("open/inner")).unwrap();
    fs::create_dir(root.join("shut")).unwrap();
    fs::write(root.join("open/note.md"), "").unwrap();
    fs::write(root.join("shut/hidden.txt"), "").unwrap();
    let expanded = HashSet::from([root.join("open")]);
    let rows: Vec<(String, usize, bool)> = visible_rows(&root, &expanded)
        .into_iter()
        .map(|row| (row.entry.name, row.depth, row.expanded))
        .collect();
    fs::remove_dir_all(&root).unwrap();
    let expected = [
        ("open", 0, true),
        ("inner", 1, false),
        ("note.md", 1, false),
        ("shut", 0, false),
    ];
    let expected: Vec<(String, usize, bool)> = expected
        .iter()
        .map(|(name, depth, open)| (name.to_string(), *depth, *open))
        .collect();
    assert_eq!(rows, expected);
}
