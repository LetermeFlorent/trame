use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use trame::term::Terminal;

use crate::pty::{Opened, TIMEOUT, screen_text};

pub(super) fn find_program(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|folder| folder.join(name))
        .find(|candidate| candidate.is_file())
}

pub(super) fn count(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|window| *window == needle)
        .count()
}

pub(super) struct Run {
    pub(super) opened: Opened,
    pub(super) raw: Vec<u8>,
    pub(super) exits: Vec<i32>,
}

impl Run {
    pub(super) fn send(&mut self, bytes: &[u8]) {
        self.opened.writer.write_all(bytes).unwrap();
    }

    pub(super) fn pump_until(&mut self, done: impl Fn(&Terminal, &[u8]) -> bool) -> bool {
        let deadline = Instant::now() + TIMEOUT;
        while !done(&self.opened.terminal, &self.raw) {
            let left = deadline.saturating_duration_since(Instant::now());
            let Ok(chunk) = self.opened.chunks.recv_timeout(left) else {
                return false;
            };
            self.raw.extend_from_slice(&chunk);
            self.opened.terminal.feed(&chunk);
            let screen = self.opened.terminal.screen_mut();
            self.exits.extend(screen.take_exit());
            let responses = screen.take_responses();
            if !responses.is_empty() {
                self.send(&responses);
            }
        }
        true
    }

    pub(super) fn screen(&self) -> String {
        screen_text(&self.opened.terminal)
    }
}
