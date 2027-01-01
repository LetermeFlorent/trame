use std::fs::{File, OpenOptions};
use std::io;
use std::mem;
use std::path::{Path, PathBuf};

use crate::files::private_folder;
use crate::log_error;

use super::slot::Slot;

const LOCK_NAME: &str = "trame.lock";

pub enum Role {
    Owner {
        folder: PathBuf,
        _lock: Option<Lock>,
    },
    Guest,
}

impl Role {
    pub fn claim(folder: Option<PathBuf>) -> Self {
        let Some(folder) = folder else {
            return Self::Guest;
        };
        match lock(&folder) {
            Ok(lock) => Self::Owner {
                folder,
                _lock: Some(lock),
            },
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Self::Guest,
            Err(error) => {
                log_error!("the session files could not be locked: {error}");
                Self::Owner {
                    folder,
                    _lock: None,
                }
            }
        }
    }

    pub fn owns(&self) -> bool {
        matches!(self, Self::Owner { .. })
    }

    pub fn folder(&self) -> Option<&Path> {
        match self {
            Self::Owner { folder, .. } => Some(folder),
            Self::Guest => None,
        }
    }

    pub fn slot(&self, index: usize) -> Slot {
        Slot::new(self.folder(), index)
    }

    pub fn hand_over(&mut self, start: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        let folder = match mem::replace(self, Self::Guest) {
            Self::Owner { folder, .. } => Some(folder),
            Self::Guest => None,
        };
        let started = start();
        if started.is_err() {
            *self = Self::claim(folder);
        }
        started
    }
}

pub struct Lock(File);

impl Drop for Lock {
    fn drop(&mut self) {
        if let Err(error) = self.0.unlock() {
            log_error!("the session files could not be unlocked: {error}");
        }
    }
}

fn lock(folder: &Path) -> io::Result<Lock> {
    private_folder(folder)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(folder.join(LOCK_NAME))?;
    file.try_lock()?;
    Ok(Lock(file))
}
