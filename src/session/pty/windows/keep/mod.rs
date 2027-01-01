mod door;
mod drain;
mod keeper;
mod owner;
mod wire;

#[cfg(test)]
mod tests;

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::os::windows::io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::ptr::{null_mut, with_exposed_provenance_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub use keeper::run;
use windows_sys::Win32::Foundation::{
    DUPLICATE_SAME_ACCESS, DuplicateHandle, ERROR_ACCESS_DENIED, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Threading::{
    CREATE_BREAKAWAY_FROM_JOB, DETACHED_PROCESS, GetCurrentProcess, NORMAL_PRIORITY_CLASS,
    OpenProcess, PROCESS_DUP_HANDLE, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess,
    WaitForSingleObject,
};
use wire::{HANDLES, Hello, Word};

use super::{Child, Held, Pty};
use crate::files::fingerprint;
use crate::log_error;
use crate::session::journal::Journal;
use crate::session::lock;
use crate::session::pty::keeping::{Keeping, Order, keeping};
use crate::session::pty::{
    Attached, DUMP_VARIABLE, KEEP_FLAG, PtyOptions, PtySize, Spawned, terminal_env, valid_tab,
};

const PIPES: &str = r"\\.\pipe\";
const PREFIX: &str = "trame-keep-";
const HELLO_WAIT: Duration = Duration::from_secs(5);
const BUSY_WAIT: Duration = Duration::from_secs(4);
const RETURN_WAIT: Duration = Duration::from_millis(500);
const BUSY_STEP: Duration = Duration::from_millis(20);
const END_WAIT_MS: u32 = 3000;
const CURSOR_QUESTION: &[u8] = b"\x1b[6n";
const CURSOR_ANSWER: &[u8] = b"\x1b[1;1R";

pub fn names() -> Vec<String> {
    let Some(keeping) = keeping() else {
        return Vec::new();
    };
    let prefix = keeping.prefix();
    let mut names: Vec<String> = fs::read_dir(PIPES)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let tab = name.strip_prefix(&prefix)?;
            valid_tab(tab).then(|| tab.to_owned())
        })
        .collect();
    names.sort_unstable();
    names
}

impl Keeping {
    fn prefix(&self) -> String {
        let folder = self.folder.as_os_str().to_string_lossy().to_lowercase();
        format!("{PREFIX}{:016x}-", fingerprint(folder.as_bytes()))
    }

    fn pipe(&self, name: &str) -> PathBuf {
        PathBuf::from(format!("{PIPES}{}{name}", self.prefix()))
    }
}

pub(in crate::session::pty) struct Control(Mutex<Option<File>>);

impl Control {
    pub(in crate::session::pty) fn resize(&self, size: PtySize) -> io::Result<()> {
        self.tell(Word::Resize(size))
    }

    fn tell(&self, word: Word) -> io::Result<()> {
        match &*lock(&self.0) {
            Some(pipe) => word.send(pipe),
            None => Ok(()),
        }
    }
}

pub(in crate::session::pty) struct Link {
    control: Arc<Control>,
    name: String,
    keeper: OwnedHandle,
    _shell: OwnedHandle,
    done: AtomicBool,
    left: AtomicBool,
}

impl Link {
    pub(in crate::session::pty) fn name(&self) -> &str {
        &self.name
    }

    pub(in crate::session::pty) fn control(&self) -> Arc<Control> {
        Arc::clone(&self.control)
    }

    pub(in crate::session::pty) fn resize(&self, size: PtySize) -> io::Result<()> {
        self.control.resize(size)
    }

    pub(in crate::session::pty) fn close(&self) {
        if !self.done.swap(true, Ordering::AcqRel) {
            let _ = self.control.tell(Word::Close);
        }
    }

    pub(in crate::session::pty) fn detach(&self) {
        if !self.done.swap(true, Ordering::AcqRel) {
            self.left.store(true, Ordering::Release);
            *lock(&self.control.0) = None;
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        if self.left.load(Ordering::Acquire) {
            return;
        }
        self.close();
        let keeper = self.keeper.as_raw_handle();
        if unsafe { WaitForSingleObject(keeper, END_WAIT_MS) } != WAIT_OBJECT_0 {
            unsafe { TerminateProcess(keeper, 1) };
        }
    }
}

pub(in crate::session::pty) fn spawn(options: &PtyOptions, name: &str) -> Option<Spawned> {
    let address = keeping()?.pipe(name);
    let (mut keeper, control) = start_keeper(options, name, &address)
        .inspect_err(|error| log_error!("the session keeper could not start: {error}"))
        .ok()?;
    let joined = Hello::receive(&control, HELLO_WAIT).and_then(|hello| {
        let held = keeper.as_handle().try_clone_to_owned()?;
        link(name, control, &hello, held)
    });
    match joined {
        Ok(spawned) => Some(spawned),
        Err(error) => {
            log_error!("the session keeper did not answer: {error}");
            let _ = keeper.kill();
            let _ = keeper.wait();
            None
        }
    }
}

fn start_keeper(
    options: &PtyOptions,
    name: &str,
    address: &Path,
) -> io::Result<(process::Child, File)> {
    let keeping = keeping().ok_or(ErrorKind::Unsupported)?;
    let door = door::open(address)?;
    let control = door::knock(address)?;
    let order = Order {
        address: address.to_path_buf(),
        size: options.size,
        program: options.shell.program.clone().into_os_string(),
        args: options.shell.args.clone(),
    };
    let mut command = Command::new(&keeping.program);
    command
        .arg(KEEP_FLAG)
        .args(order.into_args())
        .stdin(Stdio::from(door))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .envs(terminal_env(name))
        .envs(options.shell.env.iter().cloned())
        .env_remove(DUMP_VARIABLE);
    if let Some(cwd) = options.cwd {
        command.current_dir(cwd);
    }
    let flags = DETACHED_PROCESS | NORMAL_PRIORITY_CLASS;
    let keeper = match command
        .creation_flags(flags | CREATE_BREAKAWAY_FROM_JOB)
        .spawn()
    {
        Err(error) if error.raw_os_error() == Some(ERROR_ACCESS_DENIED.cast_signed()) => {
            command.creation_flags(flags).spawn()
        }
        started => started,
    }?;
    Ok((keeper, control))
}

pub fn attach(name: &str) -> io::Result<Attached> {
    let keeping = keeping().ok_or(ErrorKind::Unsupported)?;
    if !valid_tab(name) {
        return Err(ErrorKind::InvalidInput.into());
    }
    let address = keeping.pipe(name);
    let deadline = (keeping.since + BUSY_WAIT).max(Instant::now() + RETURN_WAIT);
    loop {
        match join(name, &address) {
            Err(error) if door::is_busy(&error) && Instant::now() < deadline => {
                thread::sleep(BUSY_STEP);
            }
            joined => return joined,
        }
    }
}

fn join(name: &str, address: &Path) -> io::Result<Attached> {
    let control = door::knock(address)?;
    let hello = Hello::receive(&control, HELLO_WAIT)?;
    let access = PROCESS_DUP_HANDLE | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE;
    let keeper = unsafe { OpenProcess(access, 0, hello.keeper) };
    if keeper.is_null() {
        return Err(io::Error::last_os_error());
    }
    let keeper = unsafe { OwnedHandle::from_raw_handle(keeper) };
    let spawned = link(name, control, &hello, keeper)?;
    let backlog = spawned
        .journal
        .as_ref()
        .map_or_else(Vec::new, Journal::content);
    if backlog.ends_with(CURSOR_QUESTION) {
        (&spawned.writer).write_all(CURSOR_ANSWER)?;
    }
    Ok(Attached {
        spawned,
        backlog,
        size: hello.size,
    })
}

fn link(name: &str, control: File, hello: &Hello, keeper: OwnedHandle) -> io::Result<Spawned> {
    let [shell, input, output, memory, turn] = taken(&keeper, hello.handles)?;
    let journal = Journal::adopt([memory, turn])?;
    let link = Link {
        control: Arc::new(Control(Mutex::new(Some(control)))),
        name: name.to_owned(),
        keeper,
        _shell: shell.try_clone()?,
        done: AtomicBool::new(false),
        left: AtomicBool::new(false),
    };
    Ok(Spawned {
        pty: crate::session::pty::Pty(Pty {
            held: Held::Kept(link),
            process_id: hello.shell,
        }),
        reader: File::from(output),
        writer: File::from(input),
        child: crate::session::pty::Child(Child { process: shell }),
        tab: name.to_owned(),
        journal: Some(journal),
    })
}

fn taken(keeper: &OwnedHandle, theirs: [u64; HANDLES]) -> io::Result<[OwnedHandle; HANDLES]> {
    let mut ours = Vec::with_capacity(HANDLES);
    for handle in theirs {
        let mut copy = null_mut();
        let copied = unsafe {
            DuplicateHandle(
                keeper.as_raw_handle(),
                with_exposed_provenance_mut(handle as usize),
                GetCurrentProcess(),
                &mut copy,
                0,
                0,
                DUPLICATE_SAME_ACCESS,
            )
        };
        if copied == 0 {
            return Err(io::Error::last_os_error());
        }
        ours.push(unsafe { OwnedHandle::from_raw_handle(copy) });
    }
    ours.try_into().map_err(|_| ErrorKind::InvalidData.into())
}
