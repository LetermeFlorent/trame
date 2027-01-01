mod save;
mod slot;

use std::fs;
use std::io;
#[cfg(unix)]
use std::{
    os::unix::process::CommandExt,
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

use trame::host::persist::{Role, load_from};
use trame::preferences::Preferences;
use trame::session::Transcripts;
use trame::workspace::{Snapshot, TabSnapshot, Workspace};

use crate::scratch::Scratch;

#[cfg(unix)]
const ROUNDS: usize = 200;

fn claim(scratch: &Scratch) -> Role {
    Role::claim(Some(scratch.path().to_owned()))
}

fn snapshot() -> Snapshot {
    Workspace::new().snapshot(Preferences::default(), &|_| TabSnapshot::default())
}

#[test]
fn the_first_process_owns_the_session_files() {
    let scratch = Scratch::new("persist-first");
    let first = claim(&scratch);
    let second = claim(&scratch);
    assert!(first.owns());
    assert!(!second.owns());
    assert_eq!(second.slot(0).session_path(), None);
}

#[test]
fn a_guest_process_never_prunes() {
    let scratch = Scratch::new("persist-guest");
    let _owner = claim(&scratch);
    let guest = claim(&scratch);
    let folder = scratch.path().join("text");
    fs::create_dir_all(&folder).expect("text folder");
    let kept = folder.join("owner.vt");
    fs::write(&kept, b"owner text").expect("owner text");
    let mut transcripts = Transcripts::new(guest.slot(0).transcript_dir());
    transcripts.save(&[], |_| None);
    transcripts.flush();
    assert!(kept.exists());
}

#[test]
fn a_restart_hands_the_session_files_to_the_next_process() {
    let scratch = Scratch::new("persist-handover");
    let mut first = claim(&scratch);
    let mut next = None;
    first
        .hand_over(|| {
            next = Some(claim(&scratch));
            Ok(())
        })
        .expect("the next process starts");
    assert!(!first.owns());
    assert!(next.is_some_and(|role| role.owns()));
}

#[test]
fn a_restart_that_does_not_start_keeps_the_session_files() {
    let scratch = Scratch::new("persist-failed");
    let mut role = claim(&scratch);
    let started = role.hand_over(|| Err(io::Error::other("no next process")));
    assert!(started.is_err());
    assert!(role.owns());
    assert!(!claim(&scratch).owns());
}

#[test]
#[cfg(unix)]
fn a_program_starting_at_the_same_time_never_keeps_the_session_files() {
    let scratch = Scratch::new("persist-busy");
    let done = AtomicBool::new(false);
    let lost = thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    let mut program = Command::new("/bin/sh");
                    unsafe { program.args(["-c", ":"]).pre_exec(slow) };
                    assert!(program.status().expect("a program").success());
                }
            });
        }
        let lost = (0..ROUNDS)
            .filter(|_| {
                let mut role = claim(&scratch);
                let owned = role.owns();
                let _ = role.hand_over(|| Err(io::Error::other("no next process")));
                thread::sleep(Duration::from_millis(1));
                !owned || !role.owns()
            })
            .count();
        done.store(true, Ordering::Relaxed);
        lost
    });
    assert_eq!(lost, 0, "of {ROUNDS}");
}

#[cfg(unix)]
fn slow() -> io::Result<()> {
    thread::sleep(Duration::from_millis(5));
    Ok(())
}

#[test]
fn a_guest_stays_a_guest_when_a_restart_fails() {
    let scratch = Scratch::new("persist-guest-restart");
    let owner = claim(&scratch);
    let mut guest = claim(&scratch);
    drop(owner);
    let started = guest.hand_over(|| Err(io::Error::other("no next process")));
    assert!(started.is_err());
    assert!(!guest.owns());
}

#[test]
fn an_unreadable_session_is_set_aside() {
    let scratch = Scratch::new("persist-unreadable");
    let mut role = claim(&scratch);
    let path = scratch.path().join("session.json");
    fs::write(&path, b"\xff").expect("a damaged file");
    assert!(load_from(&path, &mut role).is_none());
    assert!(path.with_extension("json.bad").exists());
    assert!(role.owns());
}

#[test]
fn a_session_that_cannot_be_set_aside_is_never_replaced() {
    let scratch = Scratch::new("persist-stuck");
    let mut role = claim(&scratch);
    let path = scratch.path().join("session.json");
    let taken = path.with_extension("json.bad").join("taken");
    fs::create_dir_all(taken).expect("a folder in the way");
    fs::write(&path, b"\xff").expect("a damaged file");
    assert!(load_from(&path, &mut role).is_none());
    assert!(!role.owns());
    assert_eq!(fs::read(&path).expect("the damaged file"), b"\xff");
}

#[cfg(unix)]
#[test]
fn the_state_folder_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("persist-private");
    let fresh = scratch.path().join("trame");
    let _new = Role::claim(Some(fresh.clone()));
    let _old = claim(&scratch);
    for folder in [fresh.as_path(), scratch.path()] {
        let found = fs::metadata(folder).expect("the folder").permissions();
        assert_eq!(found.mode() & 0o777, 0o700);
    }
}
