use std::time::Instant;

use trame::desk::{Desk, FolderTarget, Grids, Placement};
use trame::host::door::TabChange;
use trame::host::persist::{Role, load_from};
use trame::input::Command;
use trame::preferences::{Preferences, Recall};
use trame::session::{SessionId, TRANSCRIPT_SAVE_INTERVAL};
use trame::theme::Swatch;
use trame::workspace::{PaneLayout, Snapshot};

use crate::random::Random;
use crate::sandbox::Sandbox;
use crate::saved::desk_in;
use crate::support::{desk, screen, wait_for};
use crate::tabs::opened;

const STARTUP: &str = "echo startup-line";
const RUNS: usize = 300;

fn ask_again(desk: &mut Desk, id: SessionId, line: Option<&str>) {
    let change = TabChange {
        tab: desk.sessions.get(id).expect("the shell").tab().to_owned(),
        rerun: Some(line.map(str::to_owned)),
        ..TabChange::default()
    };
    assert!(desk.change_tab(&change));
}

fn settled(desk: &Desk, id: SessionId) -> String {
    let session = desk.sessions.get(id).expect("the shell");
    session.write("echo all-typed\r".to_owned());
    wait_for(desk, id, "all-typed");
    screen(desk, id)
}

fn starting_with(desk: &mut Desk, command: &str) {
    let next = desk.preferences.with_startup_command(command);
    let _ = desk.store_preferences(next);
}

fn saved_by(desk: &mut Desk) -> Snapshot {
    let _ = desk.save_session(false, None);
    let path = desk.saver.slot().session_path().expect("a session file");
    load_from(&path, &mut Role::Guest).expect("a saved session")
}

fn relaunched(sandbox: &Sandbox, snapshot: &Snapshot) -> Desk {
    let mut desk = desk_in(sandbox);
    let _ = desk.store_preferences(snapshot.preferences.clone());
    assert!(desk.restore(Some(snapshot)));
    let mut grids = Grids::default();
    for id in desk.workspace.tabs() {
        grids.add_pane(&[id], Some(id), (40, 200));
    }
    assert!(desk.start_shown(&grids));
    desk
}

#[test]
fn each_tab_types_its_own_command_again_after_a_restart() {
    for restore_text in [true, false] {
        let sandbox = Sandbox::new(&format!("desk-rerun-{restore_text}"));
        let mut first = desk_in(&sandbox);
        for _ in 0..3 {
            let _ = first.open(Placement::Tab);
        }
        first.start_queued(&Grids::default());
        let old = first.workspace.tabs();
        starting_with(&mut first, STARTUP);
        let next = Preferences {
            restore_text,
            ..first.preferences.clone()
        };
        let _ = first.store_preferences(next);
        ask_again(&mut first, old[0], Some("echo first-talk"));
        ask_again(&mut first, old[1], Some("echo second-talk"));
        first.workspace.rename_tab(old[1], "menu");
        first.workspace.set_tab_color(old[1], Some(Swatch::Teal));
        let _ = first.transcript_deadline(Instant::now() + TRANSCRIPT_SAVE_INTERVAL);
        first.transcripts.flush();
        let snapshot = saved_by(&mut first);
        let second = relaunched(&sandbox, &snapshot);
        let new = second.workspace.tabs();
        assert_eq!(new.len(), 3);
        wait_for(&second, new[0], "first-talk");
        wait_for(&second, new[1], "second-talk");
        if !restore_text {
            wait_for(&second, new[2], "startup-line");
        }
        let [one, two, three] = [0, 1, 2].map(|at| settled(&second, new[at]));
        assert!(!one.contains("second-talk") && !one.contains("startup-line"));
        assert!(!two.contains("first-talk") && !two.contains("startup-line"));
        assert!(!three.contains("-talk"), "{three:?}");
        assert_eq!(three.contains("startup-line"), !restore_text);
        assert_eq!(second.workspace.tab_name(new[1]), Some("menu"));
        assert_eq!(second.workspace.tab_color(new[1]), Some(Swatch::Teal));
        assert_eq!(second.workspace.tab_rerun(new[1]), Some("echo second-talk"));
        assert_eq!(second.workspace.tab_rerun(new[2]), None);
    }
}

#[test]
fn a_forgotten_command_is_not_typed_again() {
    let sandbox = Sandbox::new("desk-rerun-forgotten");
    let mut first = desk_in(&sandbox);
    let _ = first.open(Placement::Tab);
    first.start_queued(&Grids::default());
    let id = first.workspace.tabs()[0];
    ask_again(&mut first, id, Some("echo old-talk"));
    assert_eq!(first.workspace.tab_rerun(id), Some("echo old-talk"));
    ask_again(&mut first, id, None);
    let snapshot = saved_by(&mut first);
    assert!(!snapshot.to_json().expect("json").contains("rerun"));
    let second = relaunched(&sandbox, &snapshot);
    let text = settled(&second, second.workspace.tabs()[0]);
    assert!(!text.contains("old-talk"), "{text:?}");
}

#[test]
fn a_reopened_tab_types_its_command_and_a_new_folder_forgets_it() {
    let sandbox = Sandbox::new("desk-rerun-reopened");
    let (mut desk, _) = opened();
    let _ = desk.open(Placement::Tab);
    desk.start_queued(&Grids::default());
    let old = desk.workspace.active_tab().expect("a tab");
    ask_again(&mut desk, old, Some("echo back-again"));
    let _ = desk.close_tab(false, old);
    let panes = PaneLayout {
        panes: Vec::new(),
        dividers: Vec::new(),
    };
    let _ = desk.command(false, Command::ReopenTab, &panes);
    desk.start_queued(&Grids::default());
    let new = desk.workspace.active_tab().expect("the reopened tab");
    assert_ne!(new, old);
    wait_for(&desk, new, "back-again");
    let _ = desk.folder_picked(FolderTarget::Tab(new), sandbox.root.clone());
    desk.start_queued(&Grids::default());
    let moved = desk.workspace.active_tab().expect("the moved tab");
    assert_eq!(desk.workspace.tab_rerun(moved), None);
    assert!(!settled(&desk, moved).contains("back-again"));
}

#[test]
fn every_mix_of_commands_stays_with_its_own_tab() {
    let mut random = Random::from_clock();
    for run in 0..RUNS {
        let context = format!("seed {} run {run}", random.seed);
        let mut desk = desk();
        let count = 1 + random.below(8);
        for _ in 0..count {
            let placement = match random.below(3) {
                0 => Placement::Instance,
                _ => Placement::Tab,
            };
            let _ = desk.open(placement);
        }
        let mut wanted: Vec<Option<String>> = vec![None; count];
        let tabs = desk.workspace.tabs();
        for step in 0..random.below(20) {
            let at = random.below(count);
            wanted[at] = (random.below(4) > 0).then(|| format!("echo {run}-{step}"));
            desk.workspace
                .set_tab_rerun(tabs[at], wanted[at].as_deref());
        }
        let snapshot = saved_in_memory(&desk);
        let mut next = desk_again();
        assert!(next.restore(Some(&snapshot)), "{context}");
        let found: Vec<Option<String>> = next
            .workspace
            .tabs()
            .into_iter()
            .map(|id| next.workspace.tab_rerun(id).map(str::to_owned))
            .collect();
        assert_eq!(found, wanted, "{context}");
    }
}

fn desk_again() -> Desk {
    desk()
}

fn saved_in_memory(desk: &Desk) -> Snapshot {
    let snapshot = desk
        .workspace
        .snapshot(Preferences::default(), &|_| Default::default());
    Snapshot::from_json(&snapshot.to_json().expect("json")).expect("read back")
}

#[test]
fn nothing_is_typed_again_when_terminals_are_not_remembered() {
    let sandbox = Sandbox::new("desk-rerun-off");
    let mut first = desk_in(&sandbox);
    let _ = first.open(Placement::Tab);
    first.start_queued(&Grids::default());
    let id = first.workspace.tabs()[0];
    ask_again(&mut first, id, Some("echo old-talk"));
    let _ = first.store_preferences(first.preferences.toggle(Recall::Tabs));
    let snapshot = saved_by(&mut first);
    let second = relaunched(&sandbox, &snapshot);
    let text = settled(&second, second.workspace.tabs()[0]);
    assert!(!text.contains("old-talk"), "{text:?}");
}
