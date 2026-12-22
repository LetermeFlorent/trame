use std::fs;
use std::path::PathBuf;

use std::collections::{HashMap, HashSet};

use super::{
    FileEntry, FileTree, PAGE, Splice, create_entry, list_capped, list_folder, new_entry_path,
    splices, visible_rows,
};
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
fn big_folders_list_only_the_first_entries_then_a_count() {
    let root = scratch("big");
    for name in ["c", "a", "d", "b"] {
        fs::write(root.join(name), "").unwrap();
    }
    let listed = list_capped(&root, 2).unwrap();
    fs::remove_dir_all(&root).unwrap();
    let names: Vec<&str> = listed.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["a", "b", "\u{2026} +2"]);
    assert_eq!(listed[2].opened(), None);
}

#[test]
fn visible_rows_open_only_expanded_folders() {
    let root = scratch("rows");
    fs::create_dir_all(root.join("open/inner")).unwrap();
    fs::create_dir(root.join("shut")).unwrap();
    fs::write(root.join("open/note.md"), "").unwrap();
    fs::write(root.join("shut/hidden.txt"), "").unwrap();
    let expanded = HashSet::from([root.join("open")]);
    let rows: Vec<(String, usize, bool)> = visible_rows(&root, &expanded, &HashMap::new())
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

#[test]
fn large_folders_show_one_page_more_each_time() {
    let root = scratch("pages");
    for index in 0..PAGE + 5 {
        fs::write(root.join(format!("f{index:04}")), "").unwrap();
    }
    let first = visible_rows(&root, &HashSet::new(), &HashMap::new());
    let pages = HashMap::from([(root.clone(), 2)]);
    let all = visible_rows(&root, &HashSet::new(), &pages);
    fs::remove_dir_all(&root).unwrap();
    assert_eq!(first.len(), PAGE + 1);
    let last = first.last().unwrap();
    assert!(last.more);
    assert_eq!(last.entry.path, root);
    assert_eq!(last.entry.name, "\u{2026} +5");
    assert_eq!(all.len(), PAGE + 5);
    assert!(all.iter().all(|row| !row.more));
}

#[test]
fn a_new_entry_name_stays_inside_its_folder() {
    let root = PathBuf::from("/r");
    let named = |name| new_entry_path(&root, name);
    assert_eq!(named(" a.md "), Some(root.join("a.md")));
    assert_eq!(named("notes/"), Some(root.join("notes")));
    assert_eq!(named("d/b.txt"), Some(root.join("d").join("b.txt")));
    for bad in ["", "/", "../x", "/etc/x", "a/../b", "./a"] {
        assert_eq!(named(bad), None, "{bad}");
    }
}

#[test]
fn creating_an_entry_never_overwrites() {
    let root = scratch("create");
    let file = root.join("d").join("a.txt");
    create_entry(&file, false).unwrap();
    fs::write(&file, "kept").unwrap();
    assert!(create_entry(&file, false).is_err());
    let folder = root.join("e");
    create_entry(&folder, true).unwrap();
    assert!(create_entry(&folder, true).is_err());
    let kept = fs::read_to_string(&file).unwrap();
    fs::remove_dir_all(&root).unwrap();
    assert_eq!(kept, "kept");
}

fn random_entries(random: &mut impl FnMut(usize) -> usize, most: usize) -> Vec<FileEntry> {
    let mut entries: Vec<FileEntry> = (0..random(most + 1))
        .map(|_| {
            let letter = b"aBcDe"[random(5)] as char;
            let name = format!("{letter}{}", random(12));
            FileEntry {
                path: PathBuf::from("/x").join(&name),
                name,
                folder: random(3) == 0,
            }
        })
        .collect();
    entries.sort_by_cached_key(|e| (!e.folder, e.name.to_lowercase(), e.name.clone()));
    entries.dedup();
    entries
}

fn spliced(old: &[FileEntry], found: &[Splice]) -> Vec<FileEntry> {
    let mut list = old.to_vec();
    for splice in found {
        let end = splice.at + splice.removed;
        list.splice(splice.at..end, splice.added.iter().cloned());
    }
    list
}

#[test]
fn a_changed_folder_keeps_every_entry_that_stayed() {
    for seed in 1..=2000_u64 {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut random = |limit: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as usize % limit
        };
        let old = random_entries(&mut random, 30);
        let new = random_entries(&mut random, 30);
        let found = splices(&old, new.clone());
        assert_eq!(spliced(&old, &found), new, "seed {seed}");
        let stayed = old.iter().filter(|entry| new.contains(entry)).count();
        let removed: usize = found.iter().map(|splice| splice.removed).sum();
        let added: usize = found.iter().map(|splice| splice.added.len()).sum();
        let least = (old.len() - stayed, new.len() - stayed);
        assert_eq!((removed, added), least, "seed {seed}");
    }
}

#[test]
fn the_same_folder_changes_nothing() {
    let mut random = |limit: usize| limit / 2;
    let entries = random_entries(&mut random, 40);
    assert_eq!(splices(&entries, entries.clone()), []);
    assert_eq!(splices(&[], Vec::new()), []);
}
