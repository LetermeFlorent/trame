use std::collections::HashMap;
use std::path::{Path, PathBuf};

use trame::workspace::{DropTarget, Edge, Workspace};

use crate::snapshot::{FIRST_RESTORED_ID, restore, snapshot_of, through_json};
use crate::{pane_of, tab, workspace_with};

const NOTES: &str = "/home/ada/notes.md";

fn with_editor() -> Workspace {
    let mut workspace = workspace_with(&[1]);
    workspace.open_editor(tab(2), PathBuf::from(NOTES));
    workspace
}

#[test]
fn an_editor_tab_opens_next_to_the_active_tab_with_its_file() {
    let workspace = with_editor();
    assert_eq!(workspace.instances[0].tabs(), vec![tab(1), tab(2)]);
    assert_eq!(workspace.active_tab(), Some(tab(2)));
    assert_eq!(workspace.tab_editor(tab(2)), Some(Path::new(NOTES)));
    assert_eq!(workspace.tab_editor(tab(1)), None);
    assert_eq!(workspace.editor_tab(Path::new(NOTES)), Some(tab(2)));
    assert_eq!(workspace.editor_tab(Path::new("/other.md")), None);
}

#[test]
fn an_editor_tab_keeps_its_file_when_moved_to_another_pane() {
    let mut workspace = with_editor();
    workspace.split_active(tab(3), Edge::Right);
    let instance = workspace.instances[0].id;
    let target = DropTarget::Tabs {
        instance,
        pane: pane_of(&workspace, 3),
        index: None,
    };
    assert!(workspace.move_tab(tab(2), target));
    assert_eq!(pane_of(&workspace, 2), pane_of(&workspace, 3));
    assert_eq!(workspace.tab_editor(tab(2)), Some(Path::new(NOTES)));
}

#[test]
fn a_torn_editor_tab_carries_its_file() {
    let mut workspace = with_editor();
    let mark = workspace.take_tab(tab(2)).expect("the tab");
    assert_eq!(mark.editor.as_deref(), Some(Path::new(NOTES)));
    assert_eq!(workspace.editor_tab(Path::new(NOTES)), None);
    let mut target = workspace_with(&[7]);
    target.add_tab(tab(8));
    target.mark_tab(tab(8), mark);
    assert_eq!(target.tab_editor(tab(8)), Some(Path::new(NOTES)));
}

#[test]
fn an_editor_tab_keeps_its_file_when_its_instance_moves_window() {
    let mut source = with_editor();
    let id = source.instances[0].id;
    let moving = source.take_instance(id).expect("the instance");
    let mut target = workspace_with(&[5]);
    let renamed = HashMap::from([(tab(1), tab(11)), (tab(2), tab(12))]);
    target.adopt_instance(moving, &renamed, 1);
    assert_eq!(target.tab_editor(tab(12)), Some(Path::new(NOTES)));
    assert_eq!(target.tab_editor(tab(11)), None);
}

#[test]
fn an_editor_tab_comes_back_after_a_restart() {
    let snapshot = through_json(&snapshot_of(&with_editor(), &[]));
    let (workspace, seen) = restore(&snapshot);
    assert_eq!(seen[1].editor.as_deref(), Some(Path::new(NOTES)));
    let restored = tab(FIRST_RESTORED_ID + 2);
    assert_eq!(workspace.tab_editor(restored), Some(Path::new(NOTES)));
    assert_eq!(workspace.tab_editor(tab(FIRST_RESTORED_ID + 1)), None);
}

#[test]
fn closing_an_editor_tab_forgets_its_file() {
    let mut workspace = with_editor();
    workspace.close_tab(tab(2));
    assert_eq!(workspace.tab_editor(tab(2)), None);
}
