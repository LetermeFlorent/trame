use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::log_error;

use super::super::download;
use super::super::launch::next_arguments;
use super::super::replace::signed::{self, LIST, SIGNATURE, SignedList, release_key};
use super::super::replace::{check, swap};
use super::super::route::writable;
use super::super::version::Version;
use super::super::{PROBE_FLAG, UPDATED_FLAG};
use super::package::ARCHITECTURE;

const NEW_SUFFIX: &str = ".new";
pub const LIBC: &str = match cfg!(target_env = "musl") {
    true => "-musl",
    false => "",
};
const NAME_ATTEMPTS: u32 = 16;
const PROBE_LIMIT: Duration = Duration::from_secs(10);
const PROBE_PAUSE: Duration = Duration::from_millis(50);

pub type Probe<'a> = &'a dyn Fn(&Path) -> io::Result<()>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    Classic,
    Gnome,
}

impl Build {
    pub fn current() -> Self {
        match cfg!(feature = "gnome") {
            true => Self::Gnome,
            false => Self::Classic,
        }
    }

    pub fn asset(self, number: &str) -> String {
        match self {
            Self::Classic => format!("trame-{number}-{ARCHITECTURE}-linux{LIBC}"),
            Self::Gnome => format!("trame-{number}-{ARCHITECTURE}-linux{LIBC}-gnome"),
        }
    }
}

pub fn of(exe: &Path) -> Option<Build> {
    (env::consts::ARCH == ARCHITECTURE && writable(exe)).then(Build::current)
}

pub fn published(build: Build, version: Version) -> bool {
    let signed = download::read(version, LIST).and_then(|list| {
        let signature = download::read(version, SIGNATURE)?;
        SignedList::checked(list, signature, &release_key()?, version)
    });
    offers(signed, build, version)
}

pub fn offers(signed: io::Result<SignedList>, build: Build, version: Version) -> bool {
    let asset = build.asset(&version.number());
    let listed = match signed {
        Ok(signed) => signed.listed(&asset),
        Err(error) => {
            log_error!("the list of {version} could not be read, it is offered anyway: {error}");
            return true;
        }
    };
    if let Err(error) = &listed {
        log_error!(
            "{version} is not offered, this {build:?} build is only replaced by {asset}: {error}"
        );
    }
    listed.is_ok()
}

pub fn install(file: &Path, expected: &str, exe: &Path) -> io::Result<()> {
    place(file, expected, exe, &starts)?;
    Command::new(exe)
        .args(next_arguments(env::args_os().skip(1), Some(UPDATED_FLAG)))
        .spawn()
        .map(drop)
}

pub fn place(file: &Path, expected: &str, exe: &Path, probe: Probe) -> io::Result<()> {
    let (fresh, handle) = beside(exe)?;
    let placed = copy_beside(file, exe, handle)
        .and_then(|()| File::open(&fresh))
        .and_then(|copy| signed::confirm(expected, copy))
        .and_then(|()| check::release(&fresh))
        .and_then(|()| probe(&fresh))
        .and_then(|()| swap::replace(exe, &fresh));
    if placed.is_err() {
        swap::discard_partial(&fresh, "update");
    }
    placed
}

pub fn starts(program: &Path) -> io::Result<()> {
    let mut child = Command::new(program)
        .arg(PROBE_FLAG)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + PROBE_LIMIT;
    while Instant::now() < deadline {
        match child.try_wait()? {
            Some(status) if status.success() => return Ok(()),
            Some(status) => {
                return Err(io::Error::other(format!(
                    "the new version does not start ({status})"
                )));
            }
            None => thread::sleep(PROBE_PAUSE),
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    Err(io::Error::other("the new version did not start in time"))
}

fn beside(exe: &Path) -> io::Result<(PathBuf, File)> {
    let id = process::id();
    for attempt in 0..NAME_ATTEMPTS {
        let fresh = swap::sibling(exe, &format!(".{id}-{attempt}{NEW_SUFFIX}"));
        match OpenOptions::new().write(true).create_new(true).open(&fresh) {
            Ok(handle) => return Ok((fresh, handle)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other("no free name for the update file"))
}

fn copy_beside(file: &Path, exe: &Path, mut handle: File) -> io::Result<()> {
    io::copy(&mut File::open(file)?, &mut handle)?;
    handle.set_permissions(fs::metadata(exe)?.permissions())?;
    handle.sync_all()
}
