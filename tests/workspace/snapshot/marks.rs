use trame::session::SessionId;
use trame::theme::{Emblem, Swatch};
use trame::workspace::{Snapshot, Workspace};

use super::{FIRST_RESTORED_ID, restore, snapshot_of, through_json};
use crate::workspace_with;

const OLD_FILE: &str = r#"{"version":1,"sidebar_open":true,"font_size":14.0,"active_instance":0,"instances":[{"name":"old","active_pane":0,"root":{"Pane":{"tabs":[{"cwd":"/home/ada"},{}],"active":0}}}]}"#;

fn marked() -> Workspace {
    let mut workspace = Workspace::new();
    workspace.add_instance(Some("site".to_owned()), SessionId(1));
    workspace.add_tab(SessionId(2));
    workspace.add_instance(None, SessionId(3));
    workspace.rename_tab(SessionId(2), "server");
    workspace.set_tab_color(SessionId(2), Some(Swatch::Purple));
    workspace.set_tab_color(SessionId(3), Some(Swatch::Green));
    workspace.set_tab_emblem(SessionId(3), Some(Emblem::Server));
    let first = workspace.instances[0].id;
    workspace.set_instance_color(first, Some(Swatch::Orange));
    workspace
}

fn restored_id(position: u64) -> SessionId {
    SessionId(FIRST_RESTORED_ID + position)
}

#[test]
fn names_and_colours_survive_a_json_round_trip() {
    let snapshot = snapshot_of(&marked(), &[]);
    assert_eq!(through_json(&snapshot), snapshot);
}

#[test]
fn restoring_brings_back_every_name_and_colour() {
    let (workspace, _) = restore(&through_json(&snapshot_of(&marked(), &[])));
    assert_eq!(workspace.instances[0].color, Some(Swatch::Orange));
    assert_eq!(workspace.instances[1].color, None);
    assert_eq!(workspace.tab_name(restored_id(1)), None);
    assert_eq!(workspace.tab_name(restored_id(2)), Some("server"));
    assert_eq!(workspace.tab_color(restored_id(2)), Some(Swatch::Purple));
    assert_eq!(workspace.tab_color(restored_id(3)), Some(Swatch::Green));
    assert_eq!(workspace.tab_emblem(restored_id(3)), Some(Emblem::Server));
    assert_eq!(workspace.tab_emblem(restored_id(2)), None);
}

#[test]
fn a_session_without_marks_writes_no_extra_keys() {
    let text = snapshot_of(&workspace_with(&[1]), &[])
        .to_json()
        .expect("serializes");
    assert!(!text.contains("color"));
    assert!(!text.contains("title"));
    assert!(!text.contains("fill"));
    assert!(!text.contains("rerun"));
}

#[test]
fn a_saved_command_that_cannot_be_typed_is_dropped_alone() {
    let long = "x".repeat(1001);
    for (written, kept) in [
        ("npm start", Some("npm start")),
        ("  npm start ", Some("npm start")),
        ("", None),
        ("  ", None),
        ("ls\\nrm x", None),
        ("ls\\r", None),
        ("\\u001b[2J", None),
        (long.as_str(), None),
    ] {
        let tab = format!(r#"{{"title":"web","rerun":"{written}"}}]"#);
        let text = OLD_FILE.replace("{}]", &tab);
        let snapshot = Snapshot::from_json(&text).expect("parses");
        let (workspace, _) = restore(&snapshot);
        assert_eq!(workspace.tab_rerun(restored_id(2)), kept, "{written}");
        assert_eq!(workspace.tab_name(restored_id(2)), Some("web"));
        assert_eq!(workspace.tab_rerun(restored_id(1)), None);
    }
}

#[test]
fn an_old_session_file_still_loads_without_marks() {
    let snapshot = Snapshot::from_json(OLD_FILE).expect("old files load");
    let (workspace, seen) = restore(&snapshot);
    assert_eq!(workspace.instances[0].name, "old");
    assert_eq!(workspace.instances[0].color, None);
    assert_eq!(seen.len(), 2);
    assert_eq!(workspace.tab_name(restored_id(1)), None);
    assert_eq!(workspace.tab_color(restored_id(1)), None);
    assert!(!workspace.instances[0].fill);
    assert!(!workspace.tab_fill(restored_id(1)) && !workspace.tab_fill(restored_id(2)));
}

#[test]
fn a_blank_saved_title_is_not_a_name() {
    let text = OLD_FILE.replace("{}]", r#"{"title":"   "}]"#);
    let snapshot = Snapshot::from_json(&text).expect("parses");
    let (workspace, _) = restore(&snapshot);
    assert_eq!(workspace.tab_name(restored_id(2)), None);
}

#[test]
fn an_unknown_colour_name_is_a_parse_error() {
    let text = OLD_FILE.replace(r#""name":"old""#, r#""name":"old","color":"mauve""#);
    assert!(Snapshot::from_json(&text).is_err());
}

#[test]
fn emblems_survive_saving_and_restoring() {
    let mut workspace = marked();
    let first = workspace.instances[0].id;
    let second = workspace.instances[1].id;
    workspace.set_instance_emblem(first, Emblem::Globe);
    workspace.set_instance_emblem(second, Emblem::Server);
    let text = snapshot_of(&workspace, &[]).to_json().expect("serializes");
    assert!(text.contains("\"globe\""));
    let (restored, _) = restore(&Snapshot::from_json(&text).expect("parses"));
    assert_eq!(restored.instances[0].emblem, Emblem::Globe);
    assert_eq!(restored.instances[1].emblem, Emblem::Server);
}

#[test]
fn an_old_session_file_gets_distinct_emblems() {
    let two = OLD_FILE.replace("}}}]}", "}}},{\"name\":\"other\",\"active_pane\":0,\"root\":{\"Pane\":{\"tabs\":[{}],\"active\":0}}}]}");
    let (workspace, _) = restore(&Snapshot::from_json(&two).expect("old files load"));
    assert_eq!(workspace.instances.len(), 2);
    assert_ne!(workspace.instances[0].emblem, workspace.instances[1].emblem);
}

#[test]
fn an_unknown_emblem_name_is_a_parse_error() {
    let text = OLD_FILE.replace(r#""name":"old""#, r#""name":"old","emblem":"rocket""#);
    assert!(Snapshot::from_json(&text).is_err());
}

#[test]
fn the_coloured_background_switch_survives_a_json_round_trip() {
    let mut workspace = marked();
    let first = workspace.instances[0].id;
    workspace.set_instance_fill(first, true);
    workspace.set_tab_fill(SessionId(2), true);
    let snapshot = snapshot_of(&workspace, &[]);
    let text = snapshot.to_json().expect("serializes");
    assert!(text.contains("\"fill\": true"));
    let parsed = Snapshot::from_json(&text).expect("parses");
    assert_eq!(parsed, snapshot);
    let (restored, _) = restore(&parsed);
    assert!(restored.instances[0].fill);
    assert!(!restored.instances[1].fill);
    assert!(restored.tab_fill(restored_id(2)));
    assert!(!restored.tab_fill(restored_id(1)) && !restored.tab_fill(restored_id(3)));
}

#[test]
fn a_folded_instance_stays_folded_after_a_restart() {
    let mut workspace = marked();
    let first = workspace.instances[0].id;
    workspace.toggle_folded(first);
    let snapshot = snapshot_of(&workspace, &[]);
    let text = snapshot.to_json().expect("serializes");
    assert!(text.contains("\"folded\": true"));
    let parsed = Snapshot::from_json(&text).expect("parses");
    assert_eq!(parsed, snapshot);
    let (restored, _) = restore(&parsed);
    assert!(restored.instances[0].folded);
    assert!(!restored.instances[1].folded);
    let (old, _) = restore(&Snapshot::from_json(OLD_FILE).expect("old files load"));
    assert!(!old.instances[0].folded);
}
