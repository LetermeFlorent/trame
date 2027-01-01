#![cfg(any(unix, windows))]

mod looks;
mod process;
mod roles;
mod update;
mod window;

use std::fs;
use std::sync::Barrier;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use trame::session::pty::{PtySize, attach};

use process::{ends, eventually, is_alive, parent_of};
use roles::{BROKEN, DEEP, KILLED, LATE, MUTE, SEEN, UPDATED};
use window::{
    SIZE, Window, forgotten, join_unless_busy, keep, kill_a_window, other, rejoin_until, sum,
};

const WINDOWS: usize = 4;
const WIDER: PtySize = PtySize {
    rows: 37,
    cols: 111,
};

#[test]
fn a_killed_window_leaves_its_shell_to_the_next_one() {
    keep();
    check_the_shell_goes_on(KILLED);
}

#[cfg(windows)]
#[test]
fn a_window_killed_with_its_job_leaves_its_shell_too() {
    keep();
    check_the_shell_goes_on(roles::JOB);
}

#[cfg(windows)]
#[test]
fn a_job_that_lets_nothing_out_still_gets_its_shell() {
    keep();
    let killed = kill_a_window(roles::LOCKED);
    assert!(ends(killed.shell), "the shell left a job that forbids it");
    assert!(forgotten(&killed.tab));
}

fn widen(window: &mut Window) {
    let size = if cfg!(windows) {
        "mode con &"
    } else {
        "stty size;"
    };
    let told = (2..7).any(|round| {
        let (question, answer) = sum(round, 1013);
        window.spawned.pty.resize(WIDER).expect("resized");
        window.seen.clear();
        window.enter(&format!("{size} {question}"));
        window.read_until(&answer);
        [WIDER.rows, WIDER.cols]
            .iter()
            .all(|side| window.seen.contains(&side.to_string()))
    });
    assert!(told, "the shell kept its old size: {:?}", window.seen);
}

fn check_the_shell_goes_on(role: &str) {
    let killed = kill_a_window(role);
    assert!(is_alive(killed.shell), "the shell died with its window");
    let keeper = parent_of(killed.shell).expect("a keeper");
    let mut window = rejoin_until(&killed.tab, &sum(LATE.0, LATE.1).1);
    assert_eq!(window.shell(), killed.shell);
    assert!(window.seen.contains(&sum(SEEN.0, SEEN.1).1));
    window.compute(77, 1013);
    widen(&mut window);
    window.spawned.pty.detach();
    drop(window);
    let mut again = rejoin_until(&killed.tab, "");
    assert_eq!(again.shell(), killed.shell);
    again.exit(3);
    assert_eq!(again.spawned.child.wait(), Some(3));
    assert!(forgotten(&killed.tab));
    assert!(ends(keeper), "the keeper stayed");
    assert!(ends(killed.shell), "the shell stayed");
}

#[test]
fn a_closed_tab_ends_its_shell_and_what_runs_in_it() {
    keep();
    for told_first in [true, false] {
        let mut window = Window::open();
        window.compute(31, 1019);
        let (tab, shell) = (window.live(), window.shell());
        let job = window.start_a_job();
        let keeper = parent_of(shell).expect("a keeper");
        if told_first {
            window.spawned.pty.release();
        }
        drop(window);
        for id in [shell, job, keeper] {
            assert!(ends(id), "{id} stayed, told first: {told_first}");
        }
        assert!(forgotten(&tab));
        assert!(attach(&tab).is_err());
    }
}

#[test]
fn a_shell_that_ends_gives_its_code_and_leaves_nothing() {
    keep();
    for code in [0, 7] {
        let mut window = Window::open();
        window.compute(41, 1021);
        let (tab, shell) = (window.live(), window.shell());
        let keeper = parent_of(shell).expect("a keeper");
        window.exit(code);
        assert_eq!(window.spawned.child.wait(), Some(code));
        assert!(forgotten(&tab));
        assert!(ends(keeper), "the keeper stayed");
        drop(window.spawned.pty);
    }
}

#[test]
fn two_windows_never_take_the_same_shell() {
    keep();
    let killed = kill_a_window(KILLED);
    let start = Barrier::new(WINDOWS);
    let found = AtomicBool::new(false);
    let taken: Vec<_> = thread::scope(|scope| {
        let windows = [(); WINDOWS].map(|()| {
            scope.spawn(|| {
                start.wait();
                eventually(|| {
                    let last = found.load(Ordering::Acquire);
                    let joined = join_unless_busy(&killed.tab);
                    found.fetch_or(joined.is_some(), Ordering::AcqRel);
                    (last || joined.is_some()).then_some(joined)
                })
                .flatten()
            })
        });
        windows
            .into_iter()
            .filter_map(|window| window.join().expect("a window"))
            .collect()
    });
    assert_eq!(taken.len(), 1);
    assert!(attach(&killed.tab).is_err());
    assert_eq!(taken[0].size, SIZE);
    assert_eq!(taken[0].spawned.pty.process_id(), killed.shell);
    drop(taken);
    assert!(ends(killed.shell), "the shell stayed");
    assert!(forgotten(&killed.tab));
}

#[test]
fn a_shell_starts_even_when_nothing_can_keep_it() {
    check_role(MUTE);
    check_role(BROKEN);
    if cfg!(unix) {
        check_role(DEEP);
    }
}

#[test]
fn updates_go_through_while_kept_shells_run_the_older_versions() {
    check_role(UPDATED);
}

fn check_role(role: &str) {
    let (mut window, told) = other(role);
    let status = window.wait().expect("a window");
    assert!(status.success(), "{role}: {status}");
    let _ = fs::remove_file(told);
}

#[cfg(unix)]
#[test]
fn nobody_else_reaches_the_kept_shells() {
    use std::os::unix::fs::PermissionsExt;

    keep();
    let mode = fs::metadata(window::folder())
        .expect("a folder")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);
}
