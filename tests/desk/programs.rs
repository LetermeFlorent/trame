use trame::desk::{Desk, Grids, Placement};
use trame::host::door::TabChange;
use trame::session::SessionId;
use trame::theme::{Emblem, Swatch};

use crate::tabs::opened;

const QUESTION: &str = "Which port?";
const AGAIN: &str = "npm start";

fn shell_of(desk: &Desk, tab: SessionId) -> String {
    desk.sessions.get(tab).expect("the shell").tab().to_owned()
}

fn full_change(desk: &Desk, tab: SessionId) -> TabChange {
    TabChange {
        tab: shell_of(desk, tab),
        name: Some("tests".to_owned()),
        color: Some(Some(Swatch::Green)),
        fill: Some(true),
        icon: Some(Some(Emblem::Server)),
        ask: Some(Some(QUESTION.to_owned())),
        rerun: Some(Some(AGAIN.to_owned())),
    }
}

fn assert_changed(desk: &Desk, tab: SessionId) {
    let ws = &desk.workspace;
    assert_eq!(ws.tab_name(tab), Some("tests"));
    assert_eq!(ws.tab_color(tab), Some(Swatch::Green));
    assert!(ws.tab_fill(tab));
    assert_eq!(ws.tab_emblem(tab), Some(Emblem::Server));
    assert_eq!(ws.tab_rerun(tab), Some(AGAIN));
    assert!(desk.sessions.needs_answer(tab));
    assert_eq!(desk.sessions.question(tab).as_deref(), Some(QUESTION));
}

fn assert_plain(desk: &Desk, tab: SessionId) {
    let ws = &desk.workspace;
    assert_eq!(ws.tab_name(tab), None);
    assert_eq!(ws.tab_color(tab), None);
    assert!(!ws.tab_fill(tab));
    assert_eq!(ws.tab_emblem(tab), None);
    assert_eq!(ws.tab_rerun(tab), None);
    assert!(!desk.sessions.needs_answer(tab));
    assert_eq!(desk.sessions.question(tab), None);
}

#[test]
fn a_program_changes_only_the_tab_it_runs_in() {
    let (mut desk, first) = opened();
    let _ = desk.open(Placement::Tab);
    desk.start_queued(&Grids::default());
    let second = desk.workspace.active_tab().expect("the second tab");
    assert_ne!(shell_of(&desk, first), shell_of(&desk, second));

    assert!(desk.change_tab(&full_change(&desk, first)));
    assert_changed(&desk, first);
    assert_plain(&desk, second);

    let lost = TabChange {
        tab: "0-0-0".to_owned(),
        ..full_change(&desk, second)
    };
    assert!(!desk.change_tab(&lost));
    assert_changed(&desk, first);
    assert_plain(&desk, second);
}

#[test]
fn a_program_keeps_what_it_does_not_name_and_clears_what_it_empties() {
    let (mut desk, tab) = opened();
    assert!(desk.change_tab(&full_change(&desk, tab)));
    let nothing = TabChange {
        tab: shell_of(&desk, tab),
        name: None,
        color: None,
        fill: None,
        icon: None,
        ask: None,
        rerun: None,
    };
    assert!(desk.change_tab(&nothing));
    assert_changed(&desk, tab);

    let color_only = TabChange {
        color: Some(None),
        ..nothing.clone()
    };
    assert!(desk.change_tab(&color_only));
    assert_eq!(desk.workspace.tab_color(tab), None);
    assert_eq!(desk.workspace.tab_name(tab), Some("tests"));
    assert!(desk.sessions.needs_answer(tab));

    let emptied = TabChange {
        name: Some(String::new()),
        fill: Some(false),
        icon: Some(None),
        ask: Some(None),
        rerun: Some(None),
        ..nothing
    };
    assert!(desk.change_tab(&emptied));
    assert_plain(&desk, tab);
}

#[test]
fn only_the_enter_key_ends_a_question() {
    let (desk, tab) = opened();
    let session = desk.sessions.get(tab).expect("the shell");
    let ask = || {
        session
            .terminal()
            .screen_mut()
            .ask(Some("Sure?".to_owned()))
    };
    for (typed, still) in [
        (&b"y"[..], true),
        (b"yes\r", true),
        (b"", true),
        (b"\n", true),
        (b"\r", false),
        (b"\r\n", false),
    ] {
        ask();
        session.write(typed);
        assert_eq!(desk.sessions.needs_answer(tab), still, "{typed:?}");
    }
}
