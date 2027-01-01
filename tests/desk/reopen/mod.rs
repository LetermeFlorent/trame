mod leaving;
mod runs;
mod text;

use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use trame::desk::{Desk, Effect, Grids, Placement};
use trame::files::home_dir;
use trame::input::Command;
use trame::session::SessionId;
use trame::theme::{Emblem, Swatch};
use trame::workspace::{Edge, PaneLayout};

use crate::sandbox::Sandbox;
use crate::support::desk;
use crate::tabs::opened;

const NOTHING: [Effect; 2] = [Effect::Animate, Effect::Changed];

fn remove_once_free(folder: &Path) {
    let limit = Instant::now() + Duration::from_secs(40);
    while let Err(error) = fs::remove_dir_all(folder) {
        assert!(Instant::now() < limit, "the folder stays: {error}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn press(desk: &mut Desk) -> Vec<Effect> {
    let panes = PaneLayout {
        panes: Vec::new(),
        dividers: Vec::new(),
    };
    let effects = desk.command(false, Command::ReopenTab, &panes);
    effects.expect("a desk command").as_slice().to_vec()
}

fn reopen(desk: &mut Desk) -> SessionId {
    let effects = press(desk);
    assert!(effects.contains(&Effect::StartQueued));
    desk.start_queued(&Grids::default());
    let id = desk.workspace.active_tab().expect("the reopened tab");
    assert!(desk.sessions.get(id).is_some());
    id
}

fn add(desk: &mut Desk, placement: Placement, name: &str) -> SessionId {
    let _ = desk.open(placement);
    let id = desk.workspace.active_tab().expect("the new tab");
    desk.workspace.rename_tab(id, name);
    id
}

fn names(desk: &Desk) -> Vec<&str> {
    let tabs = desk.workspace.tabs().into_iter();
    tabs.map(|id| desk.workspace.tab_name(id).unwrap_or_default())
        .collect()
}

#[test]
fn a_closed_tab_comes_back_with_its_folder_its_look_and_its_place() {
    let sandbox = Sandbox::new("desk-reopen");
    let folder = sandbox.root.canonicalize().expect("a real folder");
    let (mut desk, first) = opened();
    desk.workspace.rename_tab(first, "left");
    let _ = desk.open_at(Placement::Tab, Some(folder.clone()));
    let old = desk.workspace.active_tab().expect("the middle tab");
    desk.workspace.rename_tab(old, "middle");
    let red = Swatch::custom(0xff0000);
    desk.workspace.set_tab_color(old, Some(red));
    desk.workspace.set_tab_fill(old, true);
    desk.workspace.set_tab_emblem(old, Some(Emblem::Server));
    add(&mut desk, Placement::Tab, "right");
    desk.start_queued(&Grids::default());
    let _ = desk.close_tab(false, old);
    assert_eq!(names(&desk), ["left", "right"]);
    let new = reopen(&mut desk);
    assert_ne!(new, old);
    assert_eq!(names(&desk), ["left", "middle", "right"]);
    assert_eq!(desk.workspace.tab_color(new), Some(red));
    assert!(desk.workspace.tab_fill(new));
    assert_eq!(desk.workspace.tab_emblem(new), Some(Emblem::Server));
    let cwd = desk
        .sessions
        .cwd(new)
        .and_then(|cwd| cwd.canonicalize().ok());
    assert_eq!(cwd, Some(folder));
}

#[test]
fn nothing_closed_changes_nothing() {
    let (mut desk, first) = opened();
    let before = desk.workspace.clone();
    assert_eq!(press(&mut desk), NOTHING);
    assert_eq!(desk.workspace, before);
    add(&mut desk, Placement::Tab, "once");
    let _ = desk.close_tab(false, first);
    reopen(&mut desk);
    let before = desk.workspace.clone();
    assert_eq!(press(&mut desk), NOTHING);
    assert_eq!(desk.workspace, before);
}

#[test]
fn of_fifty_closed_tabs_the_last_ten_come_back_last_closed_first() {
    let mut desk = desk();
    add(&mut desk, Placement::Tab, "stays");
    for index in 0..50 {
        let id = add(&mut desk, Placement::Tab, &format!("tab {index}"));
        let _ = desk.close_tab(false, id);
    }
    for index in (40..50).rev() {
        assert_ne!(press(&mut desk), NOTHING);
        let id = desk.workspace.active_tab().expect("the reopened tab");
        let expected = format!("tab {index}");
        assert_eq!(desk.workspace.tab_name(id), Some(expected.as_str()));
    }
    assert_eq!(press(&mut desk), NOTHING);
    assert_eq!(desk.workspace.tabs().len(), 11);
}

#[test]
fn a_tab_returns_to_its_instance_even_from_another_one() {
    let mut desk = desk();
    let first = add(&mut desk, Placement::Tab, "a1");
    add(&mut desk, Placement::Tab, "a2");
    add(&mut desk, Placement::Instance, "b1");
    let _ = desk.close_tab(false, first);
    assert_eq!(desk.workspace.active, 1);
    press(&mut desk);
    assert_eq!(desk.workspace.active, 0);
    assert_eq!(names(&desk), ["a1", "a2", "b1"]);
}

#[test]
fn the_tabs_of_a_closed_instance_come_back_in_order_at_the_end_of_the_open_one() {
    let mut desk = desk();
    let first = add(&mut desk, Placement::Tab, "a1");
    add(&mut desk, Placement::Tab, "a2");
    add(&mut desk, Placement::Instance, "b1");
    add(&mut desk, Placement::Tab, "b2");
    add(&mut desk, Placement::Split(Edge::Right), "b3");
    let gone = desk.workspace.instances[1].id;
    let _ = desk.close_instance(gone);
    desk.workspace.activate_tab(first);
    for expected in ["b1", "b2", "b3"] {
        press(&mut desk);
        let id = desk.workspace.active_tab().expect("the reopened tab");
        assert_eq!(desk.workspace.tab_name(id), Some(expected));
    }
    assert_eq!(press(&mut desk), NOTHING);
    assert_eq!(desk.workspace.instances.len(), 1);
    assert_eq!(names(&desk), ["a1", "a2", "b1", "b2", "b3"]);
}

#[test]
fn a_tab_whose_split_is_gone_joins_the_end_of_its_instance() {
    let mut desk = desk();
    let first = add(&mut desk, Placement::Tab, "a1");
    add(&mut desk, Placement::Tab, "a2");
    let alone = add(&mut desk, Placement::Split(Edge::Right), "split");
    let _ = desk.close_tab(false, alone);
    desk.workspace.activate_tab(first);
    press(&mut desk);
    assert_eq!(names(&desk), ["a1", "a2", "split"]);
    assert_eq!(desk.workspace.instances[0].panes.len(), 1);
}

#[test]
fn the_last_tab_of_the_window_comes_back_next_to_the_fresh_one() {
    let (mut desk, only) = opened();
    desk.workspace.rename_tab(only, "only");
    let _ = desk.close_tab(false, only);
    desk.start_queued(&Grids::default());
    assert_eq!(names(&desk), [""]);
    reopen(&mut desk);
    assert_eq!(names(&desk), ["only", ""]);
    assert!(!desk.quitting());
}

#[test]
fn a_tab_whose_folder_was_deleted_comes_back_at_home() {
    let sandbox = Sandbox::new("desk-reopen-gone");
    let folder = sandbox.root.join("gone");
    fs::create_dir(&folder).expect("a folder");
    let (mut desk, _) = opened();
    let _ = desk.open_at(Placement::Tab, Some(folder.clone()));
    desk.start_queued(&Grids::default());
    let id = desk.workspace.active_tab().expect("the tab");
    let _ = desk.close_tab(false, id);
    remove_once_free(&folder);
    let new = reopen(&mut desk);
    let home = home_dir().and_then(|home| home.canonicalize().ok());
    assert!(home.is_some());
    let cwd = desk
        .sessions
        .cwd(new)
        .and_then(|cwd| cwd.canonicalize().ok());
    assert_eq!(cwd, home);
}
