pub mod command;
mod tab;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use crate::log_error;

pub use tab::TabChange;

#[cfg(unix)]
use unix::{Entrance, ring};
#[cfg(windows)]
use windows::{Entrance, ring};

pub const OPEN: &[u8] = b"open\n";
const LONGEST: u64 = 32 * 1024;
const THREAD_NAME: &str = "trame-door";
const ATTEMPTS: u32 = 20;
const KNOCKS: u32 = 4;
const PAUSE: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    Open(Option<PathBuf>),
    Tab(TabChange),
}

pub fn knock(folder: &Path, opened: Option<&Path>) -> bool {
    let mut message = OPEN.to_vec();
    if let Some(path) = opened.and_then(Path::to_str) {
        message.extend_from_slice(path.as_bytes());
    }
    deliver(folder, &message).is_ok()
}

pub fn tell(folder: &Path, change: &TabChange) -> io::Result<()> {
    deliver(folder, change.message().as_bytes())
}

fn deliver(folder: &Path, message: &[u8]) -> io::Result<()> {
    let mut delivered = ring(folder, message);
    for _ in 1..KNOCKS {
        if delivered.is_ok() {
            break;
        }
        thread::sleep(PAUSE);
        delivered = ring(folder, message);
    }
    delivered
}

pub fn listen(folder: &Path, answer: impl Fn(Call) + Send + 'static) {
    let folder = folder.to_owned();
    let spawned = thread::Builder::new()
        .name(THREAD_NAME.to_owned())
        .spawn(move || serve(&folder, answer));
    if let Err(error) = spawned {
        log_error!("other launches cannot reach this window: {error}");
    }
}

fn serve(folder: &Path, answer: impl Fn(Call)) {
    let mut entrance = match enter(folder) {
        Ok(entrance) => entrance,
        Err(error) => return log_error!("other launches cannot reach this window: {error}"),
    };
    loop {
        match entrance.next_visitor() {
            Ok(visitor) => {
                if let Some(call) = heard(visitor) {
                    answer(call);
                }
            }
            Err(error) => return log_error!("other launches stop reaching this window: {error}"),
        }
    }
}

fn enter(folder: &Path) -> io::Result<Entrance> {
    let mut entered = Entrance::open(folder);
    for _ in 1..ATTEMPTS {
        if entered.is_ok() {
            break;
        }
        thread::sleep(PAUSE);
        entered = Entrance::open(folder);
    }
    entered
}

pub fn heard(visitor: impl Read) -> Option<Call> {
    let mut message = Vec::new();
    visitor.take(LONGEST).read_to_end(&mut message).ok()?;
    let Some(path) = message.strip_prefix(OPEN) else {
        return TabChange::heard(std::str::from_utf8(&message).ok()?).map(Call::Tab);
    };
    let path = std::str::from_utf8(path).ok()?;
    let folder = (!path.is_empty()).then(|| PathBuf::from(path));
    Some(Call::Open(folder))
}
