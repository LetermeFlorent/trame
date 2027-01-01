use std::collections::HashMap;
use std::time::{Duration, Instant};

use trame::desk::{Alert, Desk, Grids, Placement};
use trame::session::SessionId;

use crate::random::Random;
use crate::tabs::opened;

const QUIET: Duration = Duration::from_secs(5);
const RUNS: usize = 60;
const STEPS: usize = 80;

fn tabs(count: usize) -> (Desk, Vec<SessionId>) {
    let (mut desk, first) = opened();
    let mut ids = vec![first];
    for index in 1..count {
        let _ = desk.open(match index % 2 {
            0 => Placement::Instance,
            _ => Placement::Tab,
        });
        desk.start_queued(&Grids::default());
        ids.push(desk.workspace.active_tab().expect("the new tab"));
    }
    (desk, ids)
}

fn ask(desk: &Desk, id: SessionId, message: &str) {
    let text = format!("\x1b]9;{message}\x07");
    let session = desk.sessions.get(id).expect("the shell");
    session.terminal().feed(text.as_bytes());
}

fn shell(desk: &Desk, id: SessionId) -> String {
    desk.sessions.get(id).expect("the shell").tab().to_owned()
}

fn alert(desk: &mut Desk, id: SessionId, now: Instant) -> Option<Alert> {
    ask(desk, id, "Which port?");
    desk.take_alert(id, false, now)
}

#[test]
fn two_tabs_asking_at_once_both_get_their_alert() {
    let (mut desk, ids) = tabs(3);
    let now = Instant::now();
    for id in ids {
        let sent = alert(&mut desk, id, now).expect("an alert of its own");
        assert_eq!(sent.tab, shell(&desk, id));
        assert_eq!(sent.body, "Which port?");
    }
}

#[test]
fn one_tab_does_not_repeat_itself_until_the_window_was_seen() {
    let (mut desk, ids) = tabs(1);
    let start = Instant::now();
    assert!(alert(&mut desk, ids[0], start).is_some());
    let almost = start + QUIET - Duration::from_millis(1);
    assert_eq!(alert(&mut desk, ids[0], almost), None);
    assert!(alert(&mut desk, ids[0], start + QUIET).is_some());
    desk.alerts_seen();
    assert!(alert(&mut desk, ids[0], start + QUIET).is_some());
}

#[test]
fn a_tab_in_sight_or_a_switched_off_setting_stays_silent() {
    let (mut desk, ids) = tabs(1);
    let now = Instant::now();
    ask(&desk, ids[0], "seen");
    assert_eq!(desk.take_alert(ids[0], true, now), None);
    assert_eq!(desk.take_alert(ids[0], false, now), None);
    assert!(alert(&mut desk, ids[0], now).is_some());
    desk.alerts_seen();
    desk.preferences.notify_waiting = false;
    assert_eq!(alert(&mut desk, ids[0], now), None);
}

#[test]
fn an_alert_carries_the_name_of_its_tab_and_never_an_empty_text() {
    let (mut desk, ids) = tabs(1);
    desk.workspace.rename_tab(ids[0], "Fix the menu");
    let session = desk.sessions.get(ids[0]).expect("the shell");
    session.terminal().feed(b"\x07");
    let sent = desk.take_alert(ids[0], false, Instant::now());
    let sent = sent.expect("an alert");
    assert_eq!(sent.title, "Fix the menu");
    assert_eq!(sent.body, desk.strings.waiting_notice);
}

#[test]
fn a_clicked_alert_shows_its_own_tab_and_a_closed_one_changes_nothing() {
    let (mut desk, ids) = tabs(5);
    for id in &ids {
        let tab = shell(&desk, *id);
        assert!(desk.show_tab(&tab));
        assert_eq!(desk.workspace.active_tab(), Some(*id));
    }
    let gone = shell(&desk, ids[1]);
    let _ = desk.close_tab(false, ids[1]);
    let before = desk.workspace.active_tab();
    for tab in [gone.as_str(), "", "0-0-0", "é\u{0}"] {
        assert!(!desk.show_tab(tab));
        assert_eq!(desk.workspace.active_tab(), before);
    }
    assert_eq!(desk.take_alert(ids[1], false, Instant::now()), None);
}

#[test]
fn no_alert_is_ever_lost_to_another_tab() {
    let mut random = Random::from_clock();
    let (mut desk, ids) = tabs(6);
    let mut now = Instant::now();
    for run in 0..RUNS {
        desk.alerts_seen();
        let mut sent: HashMap<SessionId, Instant> = HashMap::new();
        for step in 0..STEPS {
            now += Duration::from_millis(random.below(1500) as u64);
            if random.below(12) == 0 {
                desk.alerts_seen();
                sent.clear();
            }
            let id = ids[random.below(ids.len())];
            let due = sent.get(&id).is_none_or(|at| now >= *at + QUIET);
            let got = alert(&mut desk, id, now);
            assert_eq!(
                got.map(|alert| alert.tab),
                due.then(|| shell(&desk, id)),
                "seed {} run {run} step {step}",
                random.seed
            );
            if due {
                sent.insert(id, now);
            }
        }
    }
}
