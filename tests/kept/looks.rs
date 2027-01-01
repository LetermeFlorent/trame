use std::collections::HashMap;
use std::env;
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use trame::desk::{Desk, DeskSetup, Grids, Placement};
use trame::host::persist::{Role, Saved, Slot, live_marks, load_from};
use trame::preferences::{Preferences, Recall};
use trame::session::pty::{keep_sessions, kept_names};
use trame::theme::{Appearance, Emblem, Swatch};
use trame::workspace::TabMark;

use super::process::eventually;
use super::window::{PROGRAM, sum};

const STEP: &str = "TRAME_LOOKS_STEP";
const PLACE: &str = "TRAME_LOOKS_PLACE";
const LEAVES: &str = "leaves";
const FINDS: &str = "finds";
const READY: &str = "ready";
const STAY: Duration = Duration::from_secs(60);

fn desk_in(place: &Path) -> Desk {
    Desk::new(DeskSetup {
        preferences: Preferences::default().toggle(Recall::Instances),
        slot: Slot::new(Some(place), 0),
        notifier: Arc::new(|_| {}),
        appearance: Appearance::Dark,
        icon_dir: None,
    })
}

fn look(number: usize) -> TabMark {
    TabMark {
        name: Some(format!("work {number}")),
        color: Some(Swatch::ALL[number]),
        fill: true,
        emblem: Some(Emblem::ALL[number]),
        rerun: Some(format!("echo again-{number}")),
        host: None,
    }
}

fn step(name: &str, place: &Path) -> Child {
    Command::new(env::current_exe().expect("this test"))
        .args(["looks::one_step", "--exact", "--nocapture"])
        .env(STEP, name)
        .env(PLACE, place)
        .spawn()
        .expect("a step")
}

#[test]
fn shells_left_by_a_killed_window_get_their_looks_back_when_nothing_is_remembered() {
    let place = env::temp_dir().join(format!("tk-l{}", process::id()));
    let _ = std::fs::remove_dir_all(&place);
    std::fs::create_dir_all(&place).expect("a place");
    let mut first = step(LEAVES, &place);
    let ready = place.join(READY);
    eventually(|| ready.is_file().then_some(())).expect("the first window is ready");
    first.kill().expect("killed");
    first.wait().expect("gone");
    let found = step(FINDS, &place).wait().expect("the second window");
    let _ = std::fs::remove_dir_all(&place);
    assert!(found.success());
}

#[test]
fn one_step() {
    let Some(place) = env::var_os(PLACE).map(PathBuf::from) else {
        return;
    };
    keep_sessions(PathBuf::from(PROGRAM), place.join("kept"));
    match env::var(STEP).as_deref() {
        Ok(LEAVES) => leave(&place),
        Ok(FINDS) => find(&place),
        _ => {}
    }
}

fn leave(place: &Path) {
    let mut desk = desk_in(place);
    for _ in 0..3 {
        let _ = desk.open(Placement::Tab);
    }
    desk.start_queued(&Grids::default());
    let tabs = desk.workspace.tabs();
    for (number, id) in tabs.iter().take(2).enumerate() {
        desk.workspace.mark_tab(*id, look(number));
    }
    assert!(tabs.iter().all(|id| desk.sessions.live(*id).is_some()));
    let _ = desk.save_session(false, None);
    std::fs::write(place.join(READY), "").expect("told");
    thread::sleep(STAY);
}

fn find(place: &Path) {
    let path = Slot::new(Some(place), 0).session_path().expect("a file");
    let snapshot = load_from(&path, &mut Role::Guest).expect("a saved session");
    let saved = Saved {
        slot: 0,
        snapshot: Some(snapshot.clone()),
    };
    let marks: HashMap<String, TabMark> = live_marks(&[saved]);
    assert_eq!(marks.len(), 3);
    eventually(|| (kept_names().len() == 3).then_some(())).expect("three shells left");
    let mut desk = desk_in(place);
    assert!(!desk.restore(Some(&snapshot)));
    let adopted = eventually_adopted(&mut desk, &marks);
    for (name, mark) in &marks {
        let id = adopted[name];
        assert_eq!(desk.workspace.tab_mark(id), *mark);
        let session = desk.sessions.get(id).expect("the shell");
        let (command, told) = sum(67, 1031);
        session.write(match cfg!(windows) {
            true => format!("cmd /c \"{command}\"\r"),
            false => format!("{command}\r"),
        });
        let text = || {
            let terminal = session.terminal();
            let grid = terminal.screen().grid();
            let lines = (grid.first_line()..grid.end_line()).filter_map(|line| grid.line(line));
            lines.map(|row| row.text()).collect::<String>()
        };
        eventually(|| text().contains(&told).then_some(())).expect("the same shell answers");
        assert!(!text().contains("again-"), "typed in a living shell");
    }
    let mut looks: Vec<_> = adopted
        .values()
        .map(|id| desk.workspace.tab_mark(*id))
        .collect();
    looks.sort_unstable_by(|one, other| one.name.cmp(&other.name));
    assert_eq!(looks, [TabMark::default(), look(0), look(1)]);
    desk.end_sessions();
}

fn eventually_adopted(
    desk: &mut Desk,
    marks: &HashMap<String, TabMark>,
) -> HashMap<String, trame::session::SessionId> {
    for _ in 0..200 {
        let _ = desk.adopt_live(marks.clone());
        let tabs = desk.workspace.tabs();
        if tabs.len() == marks.len() {
            let named = |id| Some((desk.sessions.live(id)?, id));
            return tabs.into_iter().filter_map(named).collect();
        }
        thread::sleep(Duration::from_millis(50));
    }
    panic!("the shells were not all found");
}
