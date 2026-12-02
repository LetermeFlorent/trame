use std::fs;
use std::time::Instant;

use trame::host::persist::Saver;

use super::{claim, snapshot};
use crate::scratch::Scratch;

#[test]
fn a_failed_save_stays_dirty() {
    let scratch = Scratch::new("persist-save");
    let mut saver = Saver::new(claim(&scratch).slot(0));
    let blocker = scratch.path().join("session.json");
    fs::create_dir(&blocker).expect("a folder in the way");
    saver.touch();
    saver.save(&snapshot());
    assert!(saver.due(Instant::now()).is_some());
    fs::remove_dir(&blocker).expect("the folder goes");
    saver.save(&snapshot());
    assert!(saver.due(Instant::now()).is_none());
}

#[test]
fn an_unsaved_change_is_due_at_the_given_time() {
    let scratch = Scratch::new("persist-due");
    let mut saver = Saver::new(claim(&scratch).slot(0));
    saver.touch();
    let now = Instant::now();
    assert_eq!(saver.due(now), Some(now));
}

#[test]
fn a_failed_save_leaves_the_session_unsaved_until_a_save_works() {
    let scratch = Scratch::new("persist-unsaved");
    let mut saver = Saver::new(claim(&scratch).slot(0));
    let blocker = scratch.path().join("session.json");
    fs::create_dir(&blocker).expect("a folder in the way");
    saver.touch();
    assert!(saver.keeps_session());
    saver.save(&snapshot());
    assert!(!saver.keeps_session());
    fs::remove_dir(&blocker).expect("the folder goes");
    saver.save(&snapshot());
    assert!(saver.keeps_session());
}
