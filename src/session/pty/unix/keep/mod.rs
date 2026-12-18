mod keeper;
mod wire;

#[cfg(test)]
mod tests;

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::net::Shutdown;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use keeper::Order;
pub use keeper::run;

use super::{Child, Pty, TERM, Waited, window_size};
use crate::log_error;
use crate::session::pty::{
    Attached, DUMP_VARIABLE, KEEP_FLAG, PtyOptions, PtySize, Spawned, terminal_env,
};

const SUFFIX: &str = ".sock";
const MAX_SOCKET_PATH: usize = 100;
const HELLO_WAIT: Duration = Duration::from_secs(5);
const BUSY_WAIT: Duration = Duration::from_secs(4);
const BUSY_STEP: Duration = Duration::from_millis(100);
const NUDGE_DELAY: Duration = Duration::from_millis(300);
const NUDGE_HOLD: Duration = Duration::from_millis(200);
const FALLBACK_SIZE: PtySize = PtySize { rows: 24, cols: 80 };

struct Keeping {
    program: PathBuf,
    folder: PathBuf,
    since: Instant,
}

static KEEPING: OnceLock<Keeping> = OnceLock::new();
static NEXT: AtomicU64 = AtomicU64::new(0);

pub fn enable(program: PathBuf, folder: PathBuf) {
    if !program.is_file() {
        return;
    }
    if let Err(error) = crate::files::private_folder(&folder) {
        log_error!("the live session folder could not be made: {error}");
        return;
    }
    let _ = KEEPING.set(Keeping {
        program,
        folder,
        since: Instant::now(),
    });
}

pub fn names() -> Vec<String> {
    let Some(keeping) = KEEPING.get() else {
        return Vec::new();
    };
    let mut names: Vec<String> = fs::read_dir(&keeping.folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let stem = name.strip_suffix(SUFFIX)?;
            valid(stem).then(|| stem.to_owned())
        })
        .collect();
    names.sort_unstable();
    names
}

pub(super) struct Link {
    control: UnixStream,
    name: String,
    left: Arc<AtomicBool>,
    done: AtomicBool,
}

impl Link {
    pub(super) fn name(&self) -> &str {
        &self.name
    }

    pub(super) fn left(&self) -> bool {
        self.left.load(Ordering::Acquire)
    }

    pub(super) fn close(&self) {
        if !self.done.swap(true, Ordering::AcqRel) {
            let _ = (&self.control).write_all(&[wire::CLOSE]);
        }
    }

    pub(super) fn detach(&self) {
        if !self.done.swap(true, Ordering::AcqRel) {
            self.left.store(true, Ordering::Release);
            let _ = self.control.shutdown(Shutdown::Both);
        }
    }
}

pub(super) struct Watch {
    control: UnixStream,
    keeper: Option<std::process::Child>,
    left: Arc<AtomicBool>,
}

impl Watch {
    pub(super) fn wait(self) -> Option<i32> {
        let code = wire::read_exit(&self.control);
        if !self.left.load(Ordering::Acquire)
            && let Some(mut keeper) = self.keeper
        {
            let _ = keeper.wait();
        }
        code
    }
}

pub(super) fn spawn(options: &PtyOptions) -> Option<Spawned> {
    let keeping = KEEPING.get()?;
    let name = fresh_name();
    let socket = keeping.socket(&name)?;
    let (ours, theirs) = UnixStream::pair().ok()?;
    let mut keeper = keeper_command(&keeping.program, options, socket, theirs)
        .spawn()
        .inspect_err(|error| log_error!("the session keeper could not start: {error}"))
        .ok()?;
    let joined = ours
        .set_read_timeout(Some(HELLO_WAIT))
        .and_then(|()| wire::read_hello(&ours))
        .and_then(|hello| ours.set_read_timeout(None).map(|()| hello))
        .and_then(|hello| ends(&hello.master, &ours).map(|ends| (hello, ends)));
    match joined {
        Ok((hello, ends)) => Some(link(name, ours, hello, ends, Some(keeper)).0),
        Err(error) => {
            log_error!("the session keeper did not answer: {error}");
            let _ = keeper.kill();
            let _ = keeper.wait();
            None
        }
    }
}

fn keeper_command(
    program: &Path,
    options: &PtyOptions,
    socket: PathBuf,
    first: UnixStream,
) -> Command {
    let order = Order {
        socket,
        size: options.size,
        program: options.shell.program.clone().into_os_string(),
        args: options.shell.args.clone(),
    };
    let mut command = Command::new(program);
    command
        .arg(KEEP_FLAG)
        .args(order.into_args())
        .stdin(Stdio::from(OwnedFd::from(first)))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .env("TERM", TERM)
        .envs(terminal_env())
        .envs(options.shell.env.iter().cloned())
        .env_remove(DUMP_VARIABLE);
    if let Some(cwd) = options.cwd {
        command.current_dir(cwd);
    }
    unsafe { command.pre_exec(leave_session) };
    command
}

pub fn attach(name: &str) -> io::Result<Attached> {
    let keeping = KEEPING.get().ok_or(ErrorKind::Unsupported)?;
    let socket = keeping
        .socket(name)
        .filter(|_| valid(name))
        .ok_or(ErrorKind::InvalidInput)?;
    let deadline = keeping.since + BUSY_WAIT;
    loop {
        let stream = UnixStream::connect(&socket).inspect_err(|error| {
            if error.kind() == ErrorKind::ConnectionRefused {
                let _ = fs::remove_file(&socket);
            }
        })?;
        stream.set_read_timeout(Some(HELLO_WAIT))?;
        match wire::read_hello(&stream) {
            Err(error) if error.kind() == ErrorKind::ResourceBusy && Instant::now() < deadline => {
                thread::sleep(BUSY_STEP);
            }
            Err(error) => return Err(error),
            Ok(hello) => {
                stream.set_read_timeout(None)?;
                let size = size_of(&hello.master);
                let ends = ends(&hello.master, &stream)?;
                let (spawned, backlog) = link(name.to_owned(), stream, hello, ends, None);
                return Ok(Attached {
                    spawned,
                    backlog,
                    size,
                });
            }
        }
    }
}

pub(super) fn nudge(master: &OwnedFd, wanted: Arc<Mutex<PtySize>>) {
    let Ok(master) = master.try_clone() else {
        return;
    };
    let _ = thread::Builder::new()
        .name("trame-nudge".into())
        .spawn(move || {
            thread::sleep(NUDGE_DELAY);
            let size = *wanted.lock().unwrap_or_else(PoisonError::into_inner);
            let off = match size.rows {
                0 | 1 => PtySize::new(1, usize::from(size.cols) + 1),
                rows => PtySize::new(usize::from(rows) - 1, usize::from(size.cols)),
            };
            set_size(&master, off);
            thread::sleep(NUDGE_HOLD);
            let size = wanted.lock().unwrap_or_else(PoisonError::into_inner);
            set_size(&master, *size);
        });
}

impl Keeping {
    fn socket(&self, name: &str) -> Option<PathBuf> {
        let path = self.folder.join(format!("{name}{SUFFIX}"));
        (path.as_os_str().len() < MAX_SOCKET_PATH).then_some(path)
    }
}

struct Ends {
    reader: File,
    writer: File,
    watched: UnixStream,
}

fn ends(master: &OwnedFd, control: &UnixStream) -> io::Result<Ends> {
    Ok(Ends {
        reader: File::from(master.try_clone()?),
        writer: File::from(master.try_clone()?),
        watched: control.try_clone()?,
    })
}

fn link(
    name: String,
    control: UnixStream,
    hello: wire::Hello,
    ends: Ends,
    keeper: Option<std::process::Child>,
) -> (Spawned, Vec<u8>) {
    let exited = Arc::new(AtomicBool::new(false));
    let left = Arc::new(AtomicBool::new(false));
    let watch = Watch {
        control: ends.watched,
        keeper,
        left: Arc::clone(&left),
    };
    let pty = Pty {
        master: hello.master,
        pid: hello.pid as libc::pid_t,
        exited: Arc::clone(&exited),
        link: Some(Link {
            control,
            name,
            left,
            done: AtomicBool::new(false),
        }),
    };
    let spawned = Spawned {
        pty: crate::session::pty::Pty(pty),
        reader: ends.reader,
        writer: ends.writer,
        child: crate::session::pty::Child(Child {
            waited: Waited::Kept(watch),
            exited,
        }),
    };
    (spawned, hello.backlog)
}

fn size_of(master: &OwnedFd) -> PtySize {
    let mut size: libc::winsize = unsafe { std::mem::zeroed() };
    if unsafe { libc::ioctl(master.as_raw_fd(), libc::TIOCGWINSZ as _, &raw mut size) } == -1
        || size.ws_row == 0
        || size.ws_col == 0
    {
        return FALLBACK_SIZE;
    }
    PtySize {
        rows: size.ws_row,
        cols: size.ws_col,
    }
}

fn set_size(master: &OwnedFd, size: PtySize) {
    let size = window_size(size);
    unsafe { libc::ioctl(master.as_raw_fd(), libc::TIOCSWINSZ as _, &raw const size) };
}

fn leave_session() -> io::Result<()> {
    if unsafe { libc::setsid() } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn fresh_name() -> String {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis());
    let count = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("{stamp:x}-{:x}-{count:x}", std::process::id())
}

fn valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f' | b'-'))
}
