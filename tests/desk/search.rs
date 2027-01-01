use trame::desk::{Desk, Grids, Placement};
use trame::session::SessionId;
use trame::term::{Step, Tally};

use crate::random::Random;
use crate::tabs::opened;

const RUNS: usize = 40;
const STEPS: usize = 60;

fn say(desk: &Desk, id: SessionId, text: &str) {
    let session = desk.sessions.get(id).expect("the shell");
    session.terminal().feed(text.as_bytes());
}

fn tabs(count: usize) -> (Desk, Vec<SessionId>) {
    let (mut desk, first) = opened();
    let mut ids = vec![first];
    for _ in 1..count {
        let _ = desk.open(Placement::Tab);
        desk.start_queued(&Grids::default());
        ids.push(desk.workspace.active_tab().expect("the new tab"));
    }
    for id in &ids {
        say(&desk, *id, "\x1bczebra\r\nzebra\r\n");
    }
    (desk, ids)
}

fn lit(desk: &Desk, id: SessionId) -> bool {
    let session = desk.sessions.get(id).expect("the shell");
    session.terminal().screen().search_tally().is_some()
}

#[test]
fn the_search_follows_the_tab_in_sight_and_leaves_no_mark_behind() {
    let (mut desk, ids) = tabs(3);
    desk.workspace.activate_tab(ids[0]);
    desk.open_search();
    desk.search("zebra");
    assert_eq!(desk.search_tally(), Some(Tally { rank: 1, total: 2 }));
    desk.step_search(Step::Older);
    assert_eq!(desk.search_count(), "2 / 2");
    desk.workspace.activate_tab(ids[2]);
    desk.follow_search();
    assert!(!lit(&desk, ids[0]));
    assert_eq!(desk.search_count(), "1 / 2");
    desk.close_search();
    assert!(ids.iter().all(|id| !lit(&desk, *id)));
    assert_eq!(desk.search_count(), "");
    desk.open_search();
    assert_eq!(desk.search_count(), "1 / 2");
}

#[test]
fn nothing_is_counted_for_an_empty_text_and_an_absent_word_is_said() {
    let (mut desk, _) = tabs(1);
    desk.search("zebra");
    assert_eq!(desk.search_tally(), None);
    desk.open_search();
    for (text, count) in [
        ("", ""),
        ("   ", ""),
        ("giraffe", desk.strings.no_result),
        ("é\u{0}\u{1f600}", desk.strings.no_result),
        ("ZEBRA", "1 / 2"),
    ] {
        desk.search(text);
        assert_eq!(desk.search_count(), count, "{text:?}");
        assert_eq!(desk.search_found(), count == "1 / 2");
        desk.step_search(Step::Newer);
    }
}

#[test]
fn a_tab_leaving_for_another_window_goes_without_its_highlight() {
    let (mut desk, ids) = tabs(2);
    desk.open_search();
    desk.search("zebra");
    assert!(lit(&desk, ids[1]));
    let torn = desk.tear_tab(ids[1]).value.expect("the tab leaves");
    let (mut target, _) = opened();
    let moved = target.receive_tab(torn, None);
    assert!(!lit(&target, moved));
    desk.follow_search();
    assert!(lit(&desk, ids[0]));
}

#[test]
fn only_the_tab_in_sight_is_ever_searched() {
    let mut random = Random::from_clock();
    for run in 0..RUNS {
        let (mut desk, mut ids) = tabs(4);
        for step in 0..STEPS {
            match random.below(8) {
                0 => desk.open_search(),
                1 => desk.close_search(),
                2 => desk.search(["zebra", "z", "", "nothing"][random.below(4)]),
                3 => desk.step_search([Step::Older, Step::Newer][random.below(2)]),
                4 if ids.len() > 1 => {
                    let id = ids.remove(random.below(ids.len()));
                    let _ = desk.close_tab(false, id);
                }
                5 => say(&desk, ids[random.below(ids.len())], "zebra\r\n"),
                _ => desk.workspace.activate_tab(ids[random.below(ids.len())]),
            }
            desk.follow_search();
            let active = desk.workspace.active_tab();
            for id in &ids {
                let wanted = desk.finder.is_open() && Some(*id) == active;
                let seed = random.seed;
                assert_eq!(lit(&desk, *id), wanted, "seed {seed} run {run} step {step}");
            }
        }
    }
}
