use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, Once, PoisonError};
use std::thread;
use std::time::Duration;

use trame::session::pty::{
    Attached, PtyOptions, PtySize, ShellCommand, Spawned, attach, keep_sessions, kept_names, spawn,
};

use super::process::{child_of, eventually};

pub const SIZE: PtySize = PtySize { rows: 24, cols: 80 };
pub const PROGRAM: &str = env!("CARGO_BIN_EXE_trame");

const ROLE: &str = "TRAME_KEPT_ROLE";
const TOLD: &str = "TRAME_KEPT_TOLD";
const FOLDER: &str = "tk-kept";
const HANG: Duration = Duration::from_secs(240);
const CURSOR_QUESTION: &str = "\x1b[6n";
const CURSOR_ANSWER: &[u8] = b"\x1b[1;1R";

#[cfg(unix)]
pub const LONG_JOB: &str = "echo run''ning; sleep 300";
#[cfg(windows)]
pub const LONG_JOB: &str = "ping -n 300 127.0.0.1";

#[cfg(unix)]
const JOB_SHOWS: &str = "running";
#[cfg(windows)]
const JOB_SHOWS: &str = "TTL=";

pub struct Window {
    pub spawned: Spawned,
    pub seen: String,
}

pub struct Killed {
    pub tab: String,
    pub shell: u32,
}

pub fn folder() -> PathBuf {
    env::temp_dir().join(FOLDER)
}

fn waits() -> MutexGuard<'static, BTreeMap<String, String>> {
    static WAITS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
    WAITS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn waiting(what: Option<String>) {
    let test = thread::current().name().unwrap_or("a thread").to_owned();
    match what {
        Some(what) => waits().insert(test, what),
        None => waits().remove(&test),
    };
}

pub fn keep() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        thread::spawn(|| {
            thread::sleep(HANG);
            let mut errors = io::stderr();
            let _ = writeln!(errors, "a kept shell never answered");
            for (test, waiting) in &*waits() {
                let _ = writeln!(errors, "{test} {waiting}");
            }
            process::abort();
        });
        #[cfg(unix)]
        if role().is_none() {
            leave_open_to_all(&folder());
        }
        keep_sessions(PathBuf::from(PROGRAM), folder());
    });
}

#[cfg(unix)]
fn leave_open_to_all(folder: &Path) {
    use std::os::unix::fs::PermissionsExt;

    fs::create_dir_all(folder).expect("a folder");
    fs::set_permissions(folder, fs::Permissions::from_mode(0o755)).expect("an open folder");
}

pub fn sum(left: u32, right: u32) -> (String, String) {
    let told = (left * right).to_string();
    if cfg!(windows) {
        (format!("set /a {left}*{right}"), told)
    } else {
        (format!("echo $(({left}*{right}))"), told)
    }
}

pub fn later(command: &str) -> String {
    if cfg!(windows) {
        format!("ping -n 4 127.0.0.1 >nul & {command}")
    } else {
        format!("sleep 3; {command}")
    }
}

pub fn shell() -> ShellCommand {
    let program = if cfg!(windows) {
        let root = env::var_os("SystemRoot").expect("a Windows folder");
        Path::new(&root).join(r"System32\cmd.exe")
    } else {
        PathBuf::from("/bin/sh")
    };
    ShellCommand {
        program,
        args: Vec::new(),
        env: Vec::new(),
    }
}

impl Window {
    pub fn open() -> Self {
        let shell = shell();
        let options = PtyOptions {
            shell: &shell,
            cwd: None,
            size: SIZE,
        };
        Self {
            spawned: spawn(&options).expect("the shell starts"),
            seen: String::new(),
        }
    }

    pub fn joined(attached: Attached) -> Self {
        Self {
            spawned: attached.spawned,
            seen: String::from_utf8_lossy(&attached.backlog).into_owned(),
        }
    }

    pub fn live(&self) -> String {
        self.spawned.pty.live().expect("a kept shell").to_owned()
    }

    pub fn shell(&self) -> u32 {
        self.spawned.pty.process_id()
    }

    pub fn enter(&mut self, line: &str) {
        let line = format!("{line}\r");
        self.spawned
            .writer
            .write_all(line.as_bytes())
            .expect("typed");
    }

    pub fn read_until(&mut self, needle: &str) {
        let mut buffer = [0; 4096];
        let mut bytes = Vec::new();
        let before = self.seen.clone();
        while !self.seen.contains(needle) {
            waiting(Some(format!("waits for {needle:?} after {:?}", self.seen)));
            let count = self
                .spawned
                .reader
                .read(&mut buffer)
                .expect("the shell answers");
            assert_ne!(count, 0, "{needle} never came: {:?}", self.seen);
            bytes.extend_from_slice(&buffer[..count]);
            self.seen = before.clone() + &String::from_utf8_lossy(&bytes);
            if String::from_utf8_lossy(&buffer[..count]).contains(CURSOR_QUESTION) {
                self.spawned
                    .writer
                    .write_all(CURSOR_ANSWER)
                    .expect("answered");
            }
        }
        waiting(None);
    }

    pub fn exit(&mut self, code: i32) {
        self.enter(&format!("exit {code}"));
        let mut reader = self.spawned.reader.try_clone().expect("a reader");
        thread::spawn(move || io::copy(&mut reader, &mut io::sink()));
    }

    pub fn start_a_job(&mut self) -> u32 {
        self.enter(LONG_JOB);
        self.read_until(JOB_SHOWS);
        eventually(|| child_of(self.shell())).expect("a job in the shell")
    }

    pub fn compute(&mut self, left: u32, right: u32) {
        let (command, told) = sum(left, right);
        self.enter(&command);
        self.read_until(&told);
    }
}

pub fn rejoin_until(name: &str, needle: &str) -> Window {
    eventually(|| {
        let window = Window::joined(join_unless_busy(name)?);
        if window.seen.contains(needle) {
            return Some(window);
        }
        window.spawned.pty.detach();
        None
    })
    .expect("the text printed meanwhile was kept")
}

pub fn join_unless_busy(name: &str) -> Option<Attached> {
    match attach(name) {
        Err(error) if error.kind() == ErrorKind::NotFound => panic!("the shell was lost"),
        joined => joined.ok(),
    }
}

pub fn forgotten(name: &str) -> bool {
    eventually(|| (!kept_names().iter().any(|kept| kept == name)).then_some(())).is_some()
}

pub fn role() -> Option<String> {
    env::var(ROLE).ok()
}

pub fn told_path() -> PathBuf {
    PathBuf::from(env::var_os(TOLD).expect("a place to tell"))
}

pub fn tell(text: &str) {
    let place = told_path();
    let draft = place.with_extension("draft");
    let mut file = File::create(&draft).expect("a draft");
    file.write_all(text.as_bytes()).expect("told");
    drop(file);
    fs::rename(draft, place).expect("told");
}

pub fn other(role: &str) -> (Child, PathBuf) {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let told = env::temp_dir().join(format!("tk-{}-{count}.txt", process::id()));
    let _ = fs::remove_file(&told);
    let child = Command::new(env::current_exe().expect("this test"))
        .args(["roles::a_window_of_its_own", "--exact", "--nocapture"])
        .env(ROLE, role)
        .env(TOLD, &told)
        .spawn()
        .expect("another window");
    (child, told)
}

pub fn kill_a_window(role: &str) -> Killed {
    let (mut window, told) = other(role);
    let text = eventually(|| fs::read_to_string(&told).ok()).expect("the window told its shell");
    window.kill().expect("killed");
    window.wait().expect("gone");
    let _ = fs::remove_file(&told);
    let (tab, shell) = text.split_once(' ').expect("a tab and a shell");
    Killed {
        tab: tab.to_owned(),
        shell: shell.parse().expect("a shell"),
    }
}
