mod command_line;
mod job;
pub(super) mod keep;
mod newborn;
mod pipes;
mod process;
#[cfg(test)]
mod tests;

pub(super) use pipes::waiting_bytes;

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
use windows_sys::Win32::System::Console::{
    COORD, ClosePseudoConsole, CreatePseudoConsole, HPCON, PSEUDOCONSOLE_INHERIT_CURSOR,
    ResizePseudoConsole,
};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};

use super::nudge::nudge;
use super::{PtyOptions, PtySize, ShellCommand, Spawned, terminal_env};
use crate::utf16::wide;
use keep::Link;
use newborn::Closing;

struct Console(HPCON);

impl Drop for Console {
    fn drop(&mut self) {
        unsafe { ClosePseudoConsole(self.0) };
    }
}

struct Seat {
    job: Option<OwnedHandle>,
    console: Option<Console>,
    shell: process::Process,
}

impl Drop for Seat {
    fn drop(&mut self) {
        let closing = Closing::of(&self.shell);
        self.job.take();
        self.console.take();
        if let Some(closing) = closing {
            closing.end_newborns();
        }
    }
}

impl Seat {
    fn resize(&self, size: PtySize) -> io::Result<()> {
        let Some(console) = &self.console else {
            return Ok(());
        };
        check(
            unsafe { ResizePseudoConsole(console.0, coord(size)) },
            "ResizePseudoConsole",
        )
    }
}

enum Held {
    Here(Seat),
    Kept(Link),
}

pub(super) struct Pty {
    held: Held,
    process_id: u32,
}

impl Pty {
    pub(super) fn resize(&self, size: PtySize) -> io::Result<()> {
        match &self.held {
            Held::Here(seat) => seat.resize(size),
            Held::Kept(link) => link.resize(size),
        }
    }

    pub(super) fn process_id(&self) -> u32 {
        self.process_id
    }

    pub(super) fn cwd(&self) -> Option<PathBuf> {
        None
    }

    pub(super) fn live(&self) -> Option<&str> {
        self.link().map(Link::name)
    }

    pub(super) fn release(&self) {
        if let Some(link) = self.link() {
            link.close();
        }
    }

    pub(super) fn detach(&self) {
        if let Some(link) = self.link() {
            link.detach();
        }
    }

    pub(super) fn nudge(&self, wanted: Arc<Mutex<PtySize>>) {
        if let Some(link) = self.link() {
            let control = link.control();
            nudge(wanted, move |size| control.resize(size));
        }
    }

    fn link(&self) -> Option<&Link> {
        match &self.held {
            Held::Here(_) => None,
            Held::Kept(link) => Some(link),
        }
    }
}

pub(super) fn shell_in_foreground(_terminal: &File, _shell: u32) -> bool {
    false
}

pub(super) struct Child {
    process: OwnedHandle,
}

impl Child {
    pub(super) fn wait(self) -> Option<i32> {
        let handle = self.process.as_raw_handle();
        if unsafe { WaitForSingleObject(handle, INFINITE) } != WAIT_OBJECT_0 {
            return None;
        }
        let mut code = 0;
        if unsafe { GetExitCodeProcess(handle, &mut code) } == 0 {
            return None;
        }
        Some(code as i32)
    }
}

pub(super) fn spawn(options: &PtyOptions, tab: String) -> io::Result<Spawned> {
    if let Some(spawned) = keep::spawn(options, &tab) {
        return Ok(spawned);
    }
    let cwd = options.cwd.map(|path| wide(path.as_os_str()));
    let extra = child_env(options, &tab);
    let started = start(options.shell, options.size, &extra, cwd.as_deref())?;
    Ok(Spawned {
        pty: super::Pty(Pty {
            held: Held::Here(started.seat),
            process_id: started.process.id,
        }),
        reader: started.output,
        writer: started.input,
        child: super::Child(Child {
            process: started.process.handle,
        }),
        tab,
        journal: None,
    })
}

struct Started {
    seat: Seat,
    process: process::Process,
    input: File,
    output: File,
}

fn start(
    shell: &ShellCommand,
    size: PtySize,
    extra: &[(OsString, OsString)],
    cwd: Option<&[u16]>,
) -> io::Result<Started> {
    let input = pipes::create_pipe()?;
    let output = pipes::create_pipe()?;
    let console = create_console(size, &input.read, &output.write)?;
    drop(input.read);
    drop(output.write);
    let mut line = command_line::command_line(shell.program.as_os_str(), &shell.args);
    let environment = command_line::environment_block(extra);
    let process = process::create_process(console.0, &mut line, &environment, cwd)?;
    let job = job::attach(&process.handle)?;
    Ok(Started {
        seat: Seat {
            job: Some(job),
            console: Some(console),
            shell: process::Process {
                handle: process.handle.try_clone()?,
                id: process.id,
            },
        },
        process,
        input: File::from(input.write),
        output: File::from(output.read),
    })
}

fn create_console(size: PtySize, input: &OwnedHandle, output: &OwnedHandle) -> io::Result<Console> {
    let mut console: HPCON = 0;
    let result = unsafe {
        CreatePseudoConsole(
            coord(size),
            input.as_raw_handle(),
            output.as_raw_handle(),
            PSEUDOCONSOLE_INHERIT_CURSOR,
            &mut console,
        )
    };
    check(result, "CreatePseudoConsole")?;
    Ok(Console(console))
}

fn child_env(options: &PtyOptions, tab: &str) -> Vec<(OsString, OsString)> {
    terminal_env(tab)
        .into_iter()
        .chain(options.shell.env.iter().cloned())
        .collect()
}

fn coord(size: PtySize) -> COORD {
    COORD {
        X: size.cols as i16,
        Y: size.rows as i16,
    }
}

fn check(result: i32, call: &str) -> io::Result<()> {
    if result < 0 {
        return Err(io::Error::other(format!(
            "{call} failed with {result:#010x}"
        )));
    }
    Ok(())
}
