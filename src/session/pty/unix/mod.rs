mod cwd;
mod foreground;
mod hook;
#[cfg(target_os = "linux")]
pub(super) mod keep;
mod open;
mod waiting;

pub(super) use foreground::shell_in_foreground;
pub(super) use hook::with_prompt_hook;
use open::open_pty;
pub(super) use waiting::waiting_bytes;

use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use super::{DUMP_VARIABLE, PtyOptions, PtySize, Spawned, terminal_env};

const TERM: &str = "xterm-256color";

pub(super) struct Pty {
    master: OwnedFd,
    pid: libc::pid_t,
    exited: Arc<AtomicBool>,
    #[cfg(target_os = "linux")]
    link: Option<keep::Link>,
}

impl Pty {
    pub(super) fn resize(&self, size: PtySize) -> io::Result<()> {
        let size = window_size(size);
        if unsafe { libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ as _, &size) } == -1 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub(super) fn process_id(&self) -> u32 {
        self.pid as u32
    }

    pub(super) fn cwd(&self) -> Option<PathBuf> {
        cwd::process_cwd(self.pid)
    }

    #[cfg(target_os = "linux")]
    pub(super) fn live(&self) -> Option<&str> {
        self.link.as_ref().map(keep::Link::name)
    }

    #[cfg(not(target_os = "linux"))]
    pub(super) fn live(&self) -> Option<&str> {
        None
    }

    pub(super) fn release(&self) {
        #[cfg(target_os = "linux")]
        if let Some(link) = &self.link {
            link.close();
        }
    }

    pub(super) fn detach(&self) {
        #[cfg(target_os = "linux")]
        if let Some(link) = &self.link {
            link.detach();
        }
    }

    pub(super) fn nudge(&self, wanted: Arc<Mutex<PtySize>>) {
        #[cfg(target_os = "linux")]
        keep::nudge(&self.master, wanted);
        #[cfg(not(target_os = "linux"))]
        drop(wanted);
    }

    fn left(&self) -> bool {
        #[cfg(target_os = "linux")]
        if let Some(link) = &self.link {
            return link.left();
        }
        false
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        if self.left() {
            return;
        }
        self.release();
        if !self.exited.load(Ordering::Acquire) {
            unsafe { libc::kill(self.pid, libc::SIGHUP) };
        }
    }
}

pub(super) struct Child {
    waited: Waited,
    exited: Arc<AtomicBool>,
}

enum Waited {
    Process(std::process::Child),
    #[cfg(target_os = "linux")]
    Kept(keep::Watch),
}

impl Child {
    pub(super) fn wait(self) -> Option<i32> {
        let code = match self.waited {
            Waited::Process(mut child) => child.wait().ok().and_then(|status| status.code()),
            #[cfg(target_os = "linux")]
            Waited::Kept(watch) => watch.wait(),
        };
        self.exited.store(true, Ordering::Release);
        code
    }
}

pub(super) fn spawn(options: &PtyOptions, tab: String) -> io::Result<Spawned> {
    #[cfg(target_os = "linux")]
    if let Some(spawned) = keep::spawn(options, &tab) {
        return Ok(spawned);
    }
    let (master, slave) = open_pty(options.size)?;
    let mut command = Command::new(&options.shell.program);
    command
        .args(&options.shell.args)
        .stdin(Stdio::from(slave.try_clone()?))
        .stdout(Stdio::from(slave.try_clone()?))
        .stderr(Stdio::from(slave))
        .env("TERM", TERM)
        .envs(terminal_env(&tab))
        .envs(options.shell.env.iter().cloned())
        .env_remove(DUMP_VARIABLE);
    if let Some(cwd) = options.cwd {
        command.current_dir(cwd);
    }
    unsafe { command.pre_exec(attach_controlling_terminal) };
    let child = command.spawn()?;
    let exited = Arc::new(AtomicBool::new(false));
    let reader = File::from(master.try_clone()?);
    let writer = File::from(master.try_clone()?);
    Ok(Spawned {
        pty: super::Pty(Pty {
            master,
            pid: child.id() as libc::pid_t,
            exited: Arc::clone(&exited),
            #[cfg(target_os = "linux")]
            link: None,
        }),
        reader,
        writer,
        child: super::Child(Child {
            waited: Waited::Process(child),
            exited,
        }),
        tab,
        journal: None,
    })
}

fn attach_controlling_terminal() -> io::Result<()> {
    if unsafe { libc::setsid() } == -1 {
        return Err(io::Error::last_os_error());
    }
    if unsafe { libc::ioctl(0, libc::TIOCSCTTY as _, 0) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(super) fn window_size(size: PtySize) -> libc::winsize {
    libc::winsize {
        ws_row: size.rows,
        ws_col: size.cols,
        ws_xpixel: 0,
        ws_ypixel: 0,
    }
}
