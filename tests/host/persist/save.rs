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

#[cfg(unix)]
mod background {
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use trame::host::persist::{Role, Saver, load_from};

    use super::super::{claim, snapshot};
    use crate::scratch::Scratch;

    const QUICK: Duration = Duration::from_millis(500);
    const HELD: Duration = Duration::from_millis(400);
    const LATE: Duration = Duration::from_secs(1);

    fn hanging_disk(scratch: &Scratch) -> PathBuf {
        let fifo = scratch.path().join("session.json.tmp");
        let made = Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo runs");
        assert!(made.success());
        fifo
    }

    fn release_after(fifo: PathBuf, delay: Duration) -> JoinHandle<Vec<u8>> {
        thread::spawn(move || {
            thread::sleep(delay);
            fs::read(&fifo).unwrap_or_default()
        })
    }

    fn finish(saver: &mut Saver) {
        let limit = Instant::now() + Duration::from_secs(10);
        while saver.writing() {
            assert!(Instant::now() < limit, "the background save never ended");
            thread::sleep(Duration::from_millis(10));
            saver.settle();
        }
    }

    #[test]
    fn a_timer_save_returns_at_once_while_the_disk_hangs() {
        let scratch = Scratch::new("persist-later-quick");
        let mut saver = Saver::new(claim(&scratch).slot(0));
        let fifo = hanging_disk(&scratch);
        saver.touch();
        let disk = release_after(fifo, LATE);
        let started = Instant::now();
        saver.save_later(&snapshot());
        saver.settle();
        assert!(started.elapsed() < QUICK);
        assert!(saver.writing());
        let now = Instant::now();
        assert!(
            saver
                .due(now)
                .is_some_and(|due| due >= now + Duration::from_secs(1))
        );
        disk.join().expect("the disk answers");
        finish(&mut saver);
    }

    #[test]
    fn no_second_write_starts_while_one_runs() {
        let scratch = Scratch::new("persist-later-single");
        let mut saver = Saver::new(claim(&scratch).slot(0));
        let fifo = hanging_disk(&scratch);
        saver.touch();
        saver.save_later(&snapshot());
        saver.touch();
        saver.save_later(&snapshot());
        let written = release_after(fifo, HELD).join().expect("the disk answers");
        finish(&mut saver);
        let one = snapshot().to_json().expect("a snapshot as text");
        assert_eq!(written, one.into_bytes());
        assert!(saver.due(Instant::now()).is_some());
    }

    #[test]
    fn a_failed_background_save_shows_until_one_works() {
        let scratch = Scratch::new("persist-later-failed");
        let mut saver = Saver::new(claim(&scratch).slot(0));
        let blocker = scratch.path().join("session.json");
        fs::create_dir(&blocker).expect("a folder in the way");
        saver.touch();
        saver.save_later(&snapshot());
        finish(&mut saver);
        assert!(!saver.keeps_session());
        assert!(saver.due(Instant::now()).is_some());
        fs::remove_dir(&blocker).expect("the folder goes");
        saver.save_later(&snapshot());
        finish(&mut saver);
        assert!(saver.keeps_session());
        assert!(saver.due(Instant::now()).is_none());
        assert!(load_from(&blocker, &mut Role::Guest).is_some());
    }

    #[test]
    fn an_exit_save_waits_for_the_running_write_and_lands_last() {
        let scratch = Scratch::new("persist-later-exit");
        let mut saver = Saver::new(claim(&scratch).slot(0));
        let fifo = hanging_disk(&scratch);
        saver.touch();
        saver.save_later(&snapshot());
        let disk = release_after(fifo, HELD);
        let mut last = snapshot();
        last.resume = true;
        let started = Instant::now();
        saver.save(&last);
        assert!(started.elapsed() >= HELD);
        assert!(!saver.writing());
        disk.join().expect("the disk answers");
        let path = saver.slot().session_path().expect("a session file");
        let saved = load_from(&path, &mut Role::Guest).expect("the last session");
        assert!(saved.resume);
    }

    #[test]
    fn stopping_waits_for_the_running_write() {
        let scratch = Scratch::new("persist-later-stop");
        let mut saver = Saver::new(claim(&scratch).slot(0));
        let fifo = hanging_disk(&scratch);
        saver.touch();
        saver.save_later(&snapshot());
        let disk = release_after(fifo, HELD);
        let started = Instant::now();
        saver.stop();
        assert!(started.elapsed() >= HELD);
        assert!(!saver.writing());
        disk.join().expect("the disk answers");
        saver.touch();
        saver.save_later(&snapshot());
        assert!(!saver.writing());
        assert!(saver.due(Instant::now()).is_none());
    }
}
