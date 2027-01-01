use std::env;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use super::super::newborn::is_console_program;
use super::super::{Started, start};
use super::process::{Cleanup, Target, WAIT_LIMIT, is_alive, snapshot, target_of, wait_until};
use crate::session::pty::{PtySize, ShellCommand};

const ROUNDS: usize = 40;
const CURSOR_QUESTION: &str = "\x1b[6n";
const CURSOR_ANSWER: &[u8] = b"\x1b[1;1R";
const SIZE: PtySize = PtySize { rows: 24, cols: 80 };

fn system(program: &str) -> PathBuf {
    let root = env::var_os("SystemRoot").expect("SystemRoot");
    Path::new(&root).join("System32").join(program)
}

fn open_cmd() -> Started {
    let shell = ShellCommand {
        program: system("cmd.exe"),
        args: vec!["/q".into()],
        env: Vec::new(),
    };
    let started = start(&shell, SIZE, &[], None).expect("a shell");
    let mut output = started.output.try_clone().expect("a reader");
    let mut input = started.input.try_clone().expect("a writer");
    thread::spawn(move || {
        let mut buffer = [0; 4096];
        while let Ok(count) = output.read(&mut buffer)
            && count > 0
        {
            if String::from_utf8_lossy(&buffer[..count]).contains(CURSOR_QUESTION) {
                let _ = input.write_all(CURSOR_ANSWER);
            }
        }
    });
    started
}

fn child_named(parent: u32, wanted: &str) -> Option<Target> {
    snapshot()
        .into_iter()
        .find(|(_, above, name)| *above == parent && name == wanted)
        .and_then(|(id, _, _)| target_of(id))
}

fn launched(started: &mut Started, line: &str, name: &str) -> Target {
    started
        .input
        .write_all(format!("{line}\r").as_bytes())
        .expect("typed");
    let deadline = Instant::now() + WAIT_LIMIT;
    loop {
        if let Some(target) = child_named(started.process.id, name) {
            return target;
        }
        assert!(Instant::now() < deadline, "{name} never started");
    }
}

#[test]
fn a_program_launched_just_before_the_close_ends_with_its_tab() {
    let mut cleanup = Cleanup::new();
    let mut left = Vec::new();
    for round in 0..ROUNDS {
        let mut started = open_cmd();
        let ping = launched(&mut started, "ping -n 120 127.0.0.1 >nul", "ping.exe");
        cleanup.push(ping);
        thread::sleep(Duration::from_millis((round % 8) as u64 * 3));
        drop(started.seat);
        if !wait_until(Duration::from_secs(2), || !is_alive(ping)) {
            left.push(round);
        }
    }
    assert!(left.is_empty(), "still running after rounds {left:?}");
}

#[test]
fn a_program_with_its_own_window_outlives_its_tab() {
    let mut cleanup = Cleanup::new();
    let mut started = open_cmd();
    let ping = launched(
        &mut started,
        "start \"\" /min ping -n 120 127.0.0.1",
        "ping.exe",
    );
    cleanup.push(ping);
    assert!(wait_until(WAIT_LIMIT, || {
        child_named(ping.pid, "conhost.exe").is_some()
    }));
    drop(started.seat);
    thread::sleep(Duration::from_secs(1));
    assert!(is_alive(ping), "a program of its own window was closed");
}

#[test]
fn a_program_left_by_a_shell_that_ended_alone_goes_on() {
    let mut cleanup = Cleanup::new();
    let mut started = open_cmd();
    let shell = target_of(started.process.id).expect("the shell");
    let ping = launched(
        &mut started,
        "start \"\" /min ping -n 120 127.0.0.1 & exit",
        "ping.exe",
    );
    cleanup.push(ping);
    assert!(wait_until(WAIT_LIMIT, || !is_alive(shell)));
    drop(started.seat);
    thread::sleep(Duration::from_secs(1));
    assert!(is_alive(ping), "a program left on purpose was closed");
}

#[test]
fn only_real_console_programs_are_recognised() {
    assert!(is_console_program(&system("ping.exe")));
    assert!(is_console_program(&system("cmd.exe")));
    assert!(!is_console_program(&system("wscript.exe")));
    assert!(!is_console_program(&system("no-such-program.exe")));
    assert!(!is_console_program(&system("")));

    let whole = fs::read(system("ping.exe")).expect("a program");
    let path = env::temp_dir().join(format!("trame-newborn-{}.bin", std::process::id()));
    let mut cleanup = Cleanup::new();
    cleanup.push_path(path.clone());
    for length in [0, 1, 0x3b, 0x3c, 0x3f, 0x40, 0x80] {
        fs::write(&path, &whole[..length]).expect("a cut copy");
        assert!(!is_console_program(&path), "cut at {length}");
    }
    let mut lost = whole[..0x200].to_vec();
    lost[0x3c..0x40].copy_from_slice(&u32::MAX.to_le_bytes());
    fs::write(&path, &lost).expect("a header out of reach");
    assert!(!is_console_program(&path));
    let text = b"#!/bin/sh\necho not a program\n".repeat(40);
    fs::write(&path, text).expect("a text");
    assert!(!is_console_program(&path));
}
