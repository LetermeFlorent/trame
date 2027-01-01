mod role;
mod saver;
mod slot;

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::files::{home_dir, write_atomic};
use crate::log_error;
use crate::preferences::{HostEntry, SshConfig};
use crate::workspace::{Snapshot, TabMark};

pub use role::Role;
pub use saver::Saver;
pub use slot::{Slot, WINDOWS_DIR, free_slot, saved_slots};

const APP_DIR: &str = "trame";
const FILE_NAME: &str = "session.json";
const TRANSCRIPT_DIR: &str = "text";
const ICON_DIR: &str = "icons";
const LOG_NAME: &str = "trame.log";
const SSH_DIR: &str = ".ssh";
const SSH_CONFIG: &str = "config";
#[cfg(test)]
const TEST_STATE_DIR: &str = "trame-test-state";

pub fn ssh_config() -> Option<SshConfig> {
    home_dir().map(|home| SshConfig::at(home.join(SSH_DIR).join(SSH_CONFIG)))
}

pub fn ssh_entry(name: &str) -> Option<HostEntry> {
    let config = ssh_config()?;
    config.entry(name).unwrap_or_else(|error| {
        log_error!("the SSH config could not be read: {error}");
        None
    })
}

#[cfg(test)]
fn state_dir() -> Option<PathBuf> {
    Some(std::env::temp_dir().join(TEST_STATE_DIR))
}

#[cfg(all(windows, not(test)))]
fn state_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

#[cfg(all(target_os = "macos", not(test)))]
fn state_dir() -> Option<PathBuf> {
    home_dir().map(|home| home.join("Library").join("Application Support"))
}

#[cfg(all(unix, not(target_os = "macos"), not(test)))]
fn state_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| home_dir().map(|home| home.join(".local").join("state")))
}

pub fn app_dir() -> Option<PathBuf> {
    state_dir().map(|dir| dir.join(APP_DIR))
}

pub fn claim() -> Role {
    Role::claim(app_dir())
}

pub fn icon_dir() -> Option<PathBuf> {
    app_dir().map(|dir| dir.join(ICON_DIR))
}

pub fn log_path() -> Option<PathBuf> {
    app_dir().map(|dir| dir.join(LOG_NAME))
}

pub struct Saved {
    pub slot: usize,
    pub snapshot: Option<Snapshot>,
}

pub fn live_marks(saved: &[Saved]) -> HashMap<String, TabMark> {
    saved
        .iter()
        .filter_map(|window| window.snapshot.as_ref())
        .flat_map(Snapshot::live_marks)
        .collect()
}

pub fn load(role: &mut Role) -> Vec<Saved> {
    let root = app_dir();
    let slots = match (role.owns(), &root) {
        (true, Some(root)) => saved_slots(root),
        _ => Vec::new(),
    };
    let mut found: Vec<Saved> = slots
        .into_iter()
        .map(|slot| Saved {
            slot,
            snapshot: Slot::new(root.as_deref(), slot)
                .session_path()
                .and_then(|path| load_from(&path, role)),
        })
        .collect();
    if found.is_empty() {
        let first = Slot::new(root.as_deref(), 0).session_path();
        let snapshot = first.and_then(|path| load_from(&path, role));
        found.push(Saved { slot: 0, snapshot });
    }
    found
}

pub fn load_from(path: &Path, role: &mut Role) -> Option<Snapshot> {
    let problem = match fs::read_to_string(path) {
        Ok(text) => match Snapshot::from_json(&text) {
            Ok(snapshot) => return Some(snapshot),
            Err(error) => error.to_string(),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => format!("the session file could not be read: {error}"),
    };
    log_error!("{problem}, starting a fresh session");
    if role.owns() && !keep_aside(path) {
        *role = Role::Guest;
    }
    None
}

fn keep_aside(path: &Path) -> bool {
    let aside = path.with_extension("json.bad");
    let moved = fs::rename(path, &aside);
    if let Err(error) = &moved {
        log_error!("the unreadable session file stays as it is: {error}");
    }
    moved.is_ok()
}

pub fn write(path: &Path, snapshot: &Snapshot) -> io::Result<()> {
    let text = snapshot.to_json().map_err(io::Error::other)?;
    write_atomic(path, text.as_bytes())
}
