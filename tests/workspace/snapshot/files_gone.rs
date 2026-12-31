use std::path::PathBuf;

use trame::workspace::{
    NodeSnapshot, PaneSnapshot, Snapshot, SnapshotError, TabSnapshot, Workspace,
};

use super::{instance_of, restore, single, snapshot_of, split_row, through_json};
use crate::random::Random;

fn file_tab() -> TabSnapshot {
    TabSnapshot {
        editor: Some(PathBuf::from("/notes/todo.md")),
        ..TabSnapshot::default()
    }
}

fn terminal(name: &str) -> TabSnapshot {
    TabSnapshot {
        title: Some(name.to_owned()),
        ..TabSnapshot::default()
    }
}

fn pane_of(tabs: Vec<TabSnapshot>, active: usize) -> NodeSnapshot {
    NodeSnapshot::Pane(PaneSnapshot {
        tabs,
        active,
        even: false,
    })
}

#[test]
fn an_old_file_with_a_file_tree_still_opens() {
    let snapshot = single(pane_of(vec![terminal("work")], 0));
    let text = snapshot.to_json().expect("serializes").replacen(
        '{',
        r#"{"file_tree_open":true,"file_tree_folder":"/srv","file_tree_height":120.0,"#,
        1,
    );
    let read = Snapshot::from_json(&text).expect("an older file parses");
    let (workspace, _) = restore(&read);
    assert_eq!(workspace.tabs().len(), 1);
    assert!(!read.to_json().expect("serializes").contains("file_tree"));
}

#[test]
fn a_saved_file_tab_goes_away_and_every_terminal_stays() {
    let tabs = vec![terminal("a"), file_tab(), terminal("b"), file_tab()];
    let (workspace, seen) = restore(&single(pane_of(tabs, 2)));
    let names: Vec<_> = seen.iter().filter_map(|tab| tab.title.as_deref()).collect();
    assert_eq!(names, ["a", "b"]);
    let shown = workspace.active_tab().expect("a shown tab");
    assert_eq!(workspace.tab_name(shown), Some("b"));
}

#[test]
fn a_pane_or_an_instance_of_files_only_goes_away() {
    let root = split_row(
        vec![1.0, 1.0],
        vec![
            pane_of(vec![file_tab()], 0),
            pane_of(vec![terminal("a")], 0),
        ],
    );
    let mut snapshot = single(root);
    snapshot
        .instances
        .push(instance_of(pane_of(vec![file_tab()], 0)));
    snapshot.active_instance = 1;
    let (workspace, _) = restore(&snapshot);
    assert_eq!(workspace.instances.len(), 1);
    assert_eq!(workspace.instances[0].panes.len(), 1);
    let shown = workspace.active_tab().expect("a shown tab");
    assert_eq!(workspace.tab_name(shown), Some("a"));
}

#[test]
fn a_session_of_files_only_counts_as_empty() {
    let snapshot = single(pane_of(vec![file_tab(), file_tab()], 9));
    let found = Workspace::restore(&snapshot, &mut |_| unreachable!("no terminal to open"));
    assert!(matches!(found, Err(SnapshotError::Empty)));
}

#[test]
fn a_file_tab_is_never_written_again() {
    let snapshot = single(pane_of(vec![file_tab()], 0));
    assert!(!snapshot.to_json().expect("serializes").contains("editor"));
}

#[test]
fn random_mixes_keep_every_terminal_in_order_with_a_valid_shown_tab() {
    let mut random = Random::from_clock();
    for _ in 0..500 {
        let count = random.below(9);
        let tabs: Vec<TabSnapshot> = (0..count)
            .map(|index| match random.below(2) {
                0 => file_tab(),
                _ => terminal(&index.to_string()),
            })
            .collect();
        let active = random.below(12);
        let wanted: Vec<String> = tabs.iter().filter_map(|tab| tab.title.clone()).collect();
        let kept_active = tabs.get(active).and_then(|tab| tab.title.clone());
        let root = split_row(
            vec![1.0, 1.0],
            vec![pane_of(tabs, active), pane_of(vec![terminal("last")], 0)],
        );
        let (workspace, seen) = restore(&single(root));
        let names: Vec<String> = seen.iter().filter_map(|tab| tab.title.clone()).collect();
        let (last, first) = names.split_last().expect("the last terminal");
        assert_eq!(first, wanted, "seed {}", random.seed);
        assert_eq!(last, "last", "seed {}", random.seed);
        let shown = workspace.active_tab().expect("a shown tab");
        if let Some(name) = kept_active {
            assert_eq!(
                workspace.tab_name(shown),
                Some(&*name),
                "seed {}",
                random.seed
            );
        }
        let again = through_json(&snapshot_of(&workspace, &[]));
        assert_eq!(restore(&again).0.tabs().len(), names.len());
    }
}
