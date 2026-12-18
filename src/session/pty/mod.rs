mod shell;

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
use unix as platform;
#[cfg(windows)]
use windows as platform;

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[cfg(windows)]
pub use shell::find_in_path;
#[cfg(unix)]
pub use shell::shell_with_prompt_hook;
pub use shell::{ShellCommand, default_shell};

pub const TERM_PROGRAM: &str = "trame";
pub const KEEP_FLAG: &str = "--keep-session";
pub(crate) const DUMP_VARIABLE: &str = "TRAME_DUMP";

const MAX_DIMENSION: usize = i16::MAX as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PtySize {
    pub rows: u16,
    pub cols: u16,
}

impl PtySize {
    pub fn new(rows: usize, cols: usize) -> Self {
        Self {
            rows: rows.clamp(1, MAX_DIMENSION) as u16,
            cols: cols.clamp(1, MAX_DIMENSION) as u16,
        }
    }
}

pub struct PtyOptions<'a> {
    pub shell: &'a ShellCommand,
    pub cwd: Option<&'a Path>,
    pub size: PtySize,
}

pub struct Spawned {
    pub pty: Pty,
    pub reader: File,
    pub writer: File,
    pub child: Child,
}

pub struct Pty(platform::Pty);

impl Pty {
    pub fn resize(&self, size: PtySize) -> io::Result<()> {
        self.0.resize(size)
    }

    pub fn process_id(&self) -> u32 {
        self.0.process_id()
    }

    pub fn cwd(&self) -> Option<PathBuf> {
        self.0.cwd()
    }
}

#[cfg(unix)]
impl Pty {
    pub fn live(&self) -> Option<&str> {
        self.0.live()
    }

    pub fn release(&self) {
        self.0.release();
    }

    pub fn detach(&self) {
        self.0.detach();
    }

    pub fn nudge(&self, wanted: Arc<Mutex<PtySize>>) {
        self.0.nudge(wanted);
    }
}

#[cfg(windows)]
impl Pty {
    pub fn live(&self) -> Option<&str> {
        None
    }

    pub fn release(&self) {}

    pub fn detach(&self) {}

    pub fn nudge(&self, _: Arc<Mutex<PtySize>>) {}
}

pub struct Attached {
    pub spawned: Spawned,
    pub backlog: Vec<u8>,
    pub size: PtySize,
}

#[cfg(target_os = "linux")]
pub fn keep_sessions(program: PathBuf, folder: PathBuf) {
    unix::keep::enable(program, folder);
}

#[cfg(not(target_os = "linux"))]
pub fn keep_sessions(_: PathBuf, _: PathBuf) {}

#[cfg(target_os = "linux")]
pub fn attach(name: &str) -> io::Result<Attached> {
    unix::keep::attach(name)
}

#[cfg(not(target_os = "linux"))]
pub fn attach(_: &str) -> io::Result<Attached> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(target_os = "linux")]
pub fn kept_names() -> Vec<String> {
    unix::keep::names()
}

#[cfg(not(target_os = "linux"))]
pub fn kept_names() -> Vec<String> {
    Vec::new()
}

#[cfg(target_os = "linux")]
pub fn keep(args: impl Iterator<Item = OsString>) -> i32 {
    unix::keep::run(args)
}

#[cfg(not(target_os = "linux"))]
pub fn keep(_: impl Iterator<Item = OsString>) -> i32 {
    1
}

pub struct Child(platform::Child);

impl Child {
    pub fn wait(self) -> Option<i32> {
        self.0.wait()
    }
}

pub fn spawn(options: &PtyOptions) -> io::Result<Spawned> {
    platform::spawn(options)
}

pub(crate) fn shell_in_foreground(terminal: &File, shell: u32) -> bool {
    platform::shell_in_foreground(terminal, shell)
}

pub(crate) fn waiting_bytes(terminal: &File) -> usize {
    platform::waiting_bytes(terminal)
}

fn terminal_env() -> [(&'static str, &'static str); 3] {
    [
        ("COLORTERM", "truecolor"),
        ("TERM_PROGRAM", TERM_PROGRAM),
        ("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION")),
    ]
}
