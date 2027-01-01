use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use crate::log_error;

pub const OLD_SUFFIX: &str = ".old";
const OLD_PLACES: u32 = 20;
const LEFTOVER_ATTEMPTS: u32 = 20;
const LEFTOVER_PAUSE: Duration = Duration::from_millis(500);

pub fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

pub fn remove_leftover(target: &Path) {
    let mut left: Vec<PathBuf> = old_places(target).filter(|old| old.exists()).collect();
    if left.is_empty() {
        return;
    }
    let spawned = thread::Builder::new()
        .name("trame-cleanup".into())
        .spawn(move || {
            for _ in 0..LEFTOVER_ATTEMPTS {
                left.retain(|old| remove(old).is_err() && old.exists());
                if left.is_empty() {
                    return;
                }
                thread::sleep(LEFTOVER_PAUSE);
            }
        });
    if let Err(error) = spawned {
        log_error!("the previous version stays on disk: {error}");
    }
}

fn old_places(target: &Path) -> impl Iterator<Item = PathBuf> {
    let more = (2..=OLD_PLACES).map(|count| format!(".{count}{OLD_SUFFIX}"));
    [OLD_SUFFIX.to_owned()]
        .into_iter()
        .chain(more)
        .map(|suffix| sibling(target, &suffix))
}

fn free_place(target: &Path) -> io::Result<PathBuf> {
    let mut refused = io::Error::from(ErrorKind::AlreadyExists);
    for old in old_places(target) {
        match remove(&old) {
            Err(error) if error.kind() != ErrorKind::NotFound => refused = error,
            _ => return Ok(old),
        }
    }
    Err(refused)
}

pub fn remove(path: &Path) -> io::Result<()> {
    match path.is_dir() {
        true => fs::remove_dir_all(path),
        false => fs::remove_file(path),
    }
}

pub fn discard_partial(path: &Path, what: &str) {
    if path.exists()
        && let Err(error) = remove(path)
    {
        log_error!("the partial {what} stays on disk: {error}");
    }
}

pub fn replace(target: &Path, fresh: &Path) -> io::Result<()> {
    let old = free_place(target)?;
    fs::rename(target, &old)?;
    let Err(error) = fs::rename(fresh, target) else {
        return Ok(());
    };
    match fs::rename(&old, target) {
        Ok(()) => Err(error),
        Err(back) => Err(io::Error::other(format!(
            "{error}, and the running version could not be put back: {back}"
        ))),
    }
}
