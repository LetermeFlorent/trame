#![cfg(target_os = "linux")]

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process;
use std::thread;
use std::time::{Duration, Instant};

use trame::session::pty::{
    Attached, PtyOptions, PtySize, ShellCommand, Spawned, attach, keep_sessions, kept_names, spawn,
};

const WAIT: Duration = Duration::from_secs(30);
const SIZE: PtySize = PtySize { rows: 24, cols: 80 };

fn start() -> Spawned {
    let shell = ShellCommand {
        program: PathBuf::from("/bin/sh"),
        args: Vec::new(),
        env: Vec::new(),
    };
    let options = PtyOptions {
        shell: &shell,
        cwd: None,
        size: SIZE,
    };
    spawn(&options).expect("the shell starts")
}

fn read_until(reader: &mut fs::File, needle: &str) {
    let deadline = Instant::now() + WAIT;
    let mut seen = Vec::new();
    let mut buffer = [0; 4096];
    while Instant::now() < deadline {
        let count = reader.read(&mut buffer).expect("the shell answers");
        seen.extend_from_slice(&buffer[..count]);
        if String::from_utf8_lossy(&seen).contains(needle) {
            return;
        }
    }
    panic!("{needle} never came");
}

fn rejoin_until(name: &str, needle: &str) -> Attached {
    let deadline = Instant::now() + WAIT;
    loop {
        let joined = attach(name).expect("joined again");
        let found = String::from_utf8_lossy(&joined.backlog).contains(needle);
        if found || Instant::now() > deadline {
            assert!(found, "{needle} was not kept");
            return joined;
        }
        joined.spawned.pty.detach();
        thread::sleep(Duration::from_millis(100));
    }
}

fn wait_until_none_kept() {
    let deadline = Instant::now() + WAIT;
    while !kept_names().is_empty() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    assert!(kept_names().is_empty());
}

#[test]
fn a_shell_outlives_its_window_and_ends_with_its_tab() {
    let folder = env::temp_dir().join(format!("tk-{}", process::id()));
    let _ = fs::remove_dir_all(&folder);
    keep_sessions(PathBuf::from(env!("CARGO_BIN_EXE_trame")), folder.clone());
    let Spawned {
        pty,
        mut reader,
        mut writer,
        child,
        ..
    } = start();
    let name = pty.live().expect("a kept shell").to_owned();
    assert_eq!(kept_names(), vec![name.clone()]);
    writer.write_all(b"echo first-$((2+3))\n").expect("typed");
    read_until(&mut reader, "first-5");
    pty.detach();
    drop((pty, reader, child));
    thread::sleep(Duration::from_millis(200));
    writer.write_all(b"echo away-$((6*7))\n").expect("typed");
    drop(writer);
    let mut again = rejoin_until(&name, "away-42");
    assert_eq!(again.size, SIZE);
    again.spawned.writer.write_all(b"exit 3\n").expect("typed");
    assert_eq!(again.spawned.child.wait(), Some(3));
    wait_until_none_kept();
    let closed = start();
    let name = closed.pty.live().expect("a kept shell").to_owned();
    closed.pty.release();
    drop(closed.pty);
    assert_eq!(closed.child.wait(), None);
    assert!(attach(&name).is_err());
    wait_until_none_kept();
    let _ = fs::remove_dir_all(&folder);
}
