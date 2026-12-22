use std::env;
use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::keeper::{Order, serve};
use super::{valid_tab, wire};
use crate::session::journal::Journal;
use crate::session::pty::PtySize;

const WAIT: Duration = Duration::from_secs(20);

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = env::temp_dir().join(format!("tk-{}-{name}", process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("the folder is made");
        Self(path)
    }

    fn socket(&self) -> PathBuf {
        self.0.join("s.sock")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn keep(socket: PathBuf) -> (UnixStream, JoinHandle<std::io::Result<()>>) {
    let (ours, theirs) = UnixStream::pair().expect("a socket pair");
    let order = Order {
        socket,
        size: PtySize::new(24, 80),
        program: "/bin/sh".into(),
        args: Vec::new(),
    };
    (ours, thread::spawn(move || serve(order, theirs)))
}

fn read_until(master: &mut File, needle: &str) -> String {
    let deadline = Instant::now() + WAIT;
    let mut seen = Vec::new();
    let mut buffer = [0; 4096];
    while Instant::now() < deadline {
        let count = master.read(&mut buffer).expect("the shell answers");
        seen.extend_from_slice(&buffer[..count]);
        let text = String::from_utf8_lossy(&seen).into_owned();
        if text.contains(needle) {
            return text;
        }
    }
    panic!("{needle} never came");
}

fn eventually(check: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + WAIT;
    while Instant::now() < deadline {
        if check() {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn output_written_while_away_comes_back_on_the_next_hello() {
    let folder = Folder::new("away");
    let (first, keeper) = keep(folder.socket());
    let hello = wire::read_hello(&first).expect("a hello");
    assert!(hello.backlog.is_empty());
    let mut master = File::from(hello.master);
    master.write_all(b"echo ready-$((2+3))\n").expect("typed");
    read_until(&mut master, "ready-5");
    drop(first);
    thread::sleep(Duration::from_millis(200));
    master.write_all(b"echo kept-$((6*7))\n").expect("typed");
    assert!(eventually(|| {
        let Ok(second) = UnixStream::connect(folder.socket()) else {
            return false;
        };
        let hello = wire::read_hello(&second).expect("a hello");
        let found = String::from_utf8_lossy(&hello.backlog).contains("kept-42");
        if found {
            (&second).write_all(&[wire::CLOSE]).expect("closed");
            assert_eq!(wire::read_exit(&second), None);
        }
        found
    }));
    keeper.join().expect("the keeper ends").expect("no error");
    assert!(!folder.socket().exists());
}

#[test]
fn text_read_by_a_window_that_died_comes_back_on_the_next_hello() {
    let folder = Folder::new("died");
    let (first, keeper) = keep(folder.socket());
    let hello = wire::read_hello(&first).expect("a hello");
    let journal = Journal::adopt(hello.journal.expect("a journal")).expect("adopted");
    let mut master = File::from(hello.master);
    master.write_all(b"echo seen-$((2+3))\n").expect("typed");
    journal.record(read_until(&mut master, "seen-5").as_bytes());
    drop((first, journal));
    thread::sleep(Duration::from_millis(200));
    master.write_all(b"echo away-$((6*7))\n").expect("typed");
    assert!(eventually(|| {
        let Ok(second) = UnixStream::connect(folder.socket()) else {
            return false;
        };
        let hello = wire::read_hello(&second).expect("a hello");
        let text = String::from_utf8_lossy(&hello.backlog).into_owned();
        assert!(text.contains("seen-5"));
        let found = text.contains("away-42");
        if found {
            let journal = Journal::adopt(hello.journal.expect("a journal")).expect("adopted");
            assert_eq!(journal.fed(), hello.backlog.len() as u64);
            (&second).write_all(&[wire::CLOSE]).expect("closed");
            assert_eq!(wire::read_exit(&second), None);
        }
        found
    }));
    keeper.join().expect("the keeper ends").expect("no error");
}

#[test]
fn a_second_client_is_told_busy_while_one_is_held() {
    let folder = Folder::new("busy");
    let (first, keeper) = keep(folder.socket());
    let _hello = wire::read_hello(&first).expect("a hello");
    let second = UnixStream::connect(folder.socket()).expect("connected");
    let error = wire::read_hello(&second).err().expect("refused");
    assert_eq!(error.kind(), ErrorKind::ResourceBusy);
    (&first).write_all(&[wire::CLOSE]).expect("closed");
    keeper.join().expect("the keeper ends").expect("no error");
    assert!(!folder.socket().exists());
}

#[test]
fn the_exit_code_reaches_the_client() {
    let folder = Folder::new("exit");
    let (first, keeper) = keep(folder.socket());
    let hello = wire::read_hello(&first).expect("a hello");
    let mut master = File::from(hello.master);
    master.write_all(b"exit 7\n").expect("typed");
    assert_eq!(wire::read_exit(&first), Some(7));
    keeper.join().expect("the keeper ends").expect("no error");
    assert!(!folder.socket().exists());
}

#[test]
fn the_order_survives_its_own_arguments() {
    let order = Order {
        socket: "/run/x.sock".into(),
        size: PtySize::new(30, 120),
        program: "/bin/bash".into(),
        args: vec!["-l".into(), "--".into()],
    };
    let parsed = Order::parse(order.into_args().into_iter()).expect("parsed");
    assert_eq!(parsed.socket, PathBuf::from("/run/x.sock"));
    assert_eq!(parsed.size, PtySize::new(30, 120));
    assert_eq!(parsed.program, "/bin/bash");
    assert_eq!(parsed.args, vec!["-l", "--"]);
}

#[test]
fn only_plain_names_lead_to_a_socket() {
    assert!(valid_tab("19a3f-4c2-0"));
    assert!(!valid_tab("../x"));
    assert!(!valid_tab("A1"));
    assert!(!valid_tab(""));
}
