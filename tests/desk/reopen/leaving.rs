use trame::desk::{Desk, Grids, Placement};
use trame::host::quit::Quit;
use trame::session::SessionId;

use super::{NOTHING, add, names, press, reopen};
use crate::support::desk;
use crate::tabs::opened;

fn two() -> (Desk, SessionId) {
    let mut desk = desk();
    add(&mut desk, Placement::Tab, "stays");
    let second = add(&mut desk, Placement::Tab, "leaves");
    (desk, second)
}

#[test]
fn a_tab_or_an_instance_moved_to_another_window_is_not_closed() {
    let (mut source, second) = two();
    let torn = source.tear_tab(second).value.expect("a torn tab");
    let mut target = desk();
    let _ = target.adopt_torn(torn);
    add(&mut source, Placement::Instance, "given");
    let given = source.workspace.instances[1].id;
    assert!(source.give_instance(given).value.is_some());
    assert_eq!(press(&mut source), NOTHING);
    assert_eq!(press(&mut target), NOTHING);
    assert_eq!(names(&source), ["stays"]);
}

#[test]
fn quitting_keeps_nothing_to_reopen() {
    let (mut desk, second) = two();
    let _ = desk.close_tab(true, second);
    assert_eq!(press(&mut desk), NOTHING);
    let (mut desk, second) = two();
    desk.quit_with(Quit::Close);
    let _ = desk.close_tab(false, second);
    assert_eq!(press(&mut desk), NOTHING);
    let (mut desk, _) = two();
    let only = desk.workspace.instances[0].id;
    let _ = desk.close_instance(only);
    assert_eq!(desk.take_quit(), Some(Quit::Close));
    assert_eq!(press(&mut desk), NOTHING);
    assert!(desk.workspace.is_empty());
}

#[test]
fn a_tab_whose_shell_ended_comes_back_too() {
    let (mut desk, first) = opened();
    desk.workspace.rename_tab(first, "ended");
    add(&mut desk, Placement::Tab, "stays");
    desk.start_queued(&Grids::default());
    let _ = desk.shell_exited(false, first);
    assert_eq!(names(&desk), ["stays"]);
    reopen(&mut desk);
    assert_eq!(names(&desk), ["ended", "stays"]);
}
