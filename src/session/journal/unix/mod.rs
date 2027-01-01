#[cfg(any(target_os = "linux", target_os = "android"))]
mod memory;
#[cfg(not(any(target_os = "linux", target_os = "android")))]
mod temporary;

#[cfg(any(target_os = "linux", target_os = "android"))]
use memory as system;
#[cfg(not(any(target_os = "linux", target_os = "android")))]
use temporary as system;

use std::fs::File;
use std::io::{self, ErrorKind};
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt;

use super::{DATA, HEAD_LEN, Head};

const PAGE: u64 = 4096;

pub type Shared = OwnedFd;

pub(super) struct Store(File);

pub(super) struct Turn<'a>(&'a File);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let _ = system::unlock(self.0);
    }
}

impl Store {
    pub(super) fn create() -> io::Result<Self> {
        system::create().map(Self)
    }

    pub(super) fn share(&self) -> io::Result<Shared> {
        system::share(&self.0).map(Into::into)
    }

    pub(super) fn adopt(shared: Shared) -> io::Result<Self> {
        Ok(Self(shared.into()))
    }

    pub(super) fn wait_turn(&self) -> Turn<'_> {
        while system::lock(&self.0).is_err_and(|error| error.kind() == ErrorKind::Interrupted) {}
        Turn(&self.0)
    }

    pub(super) fn read_head(&self, bytes: &mut [u8; HEAD_LEN]) -> io::Result<()> {
        self.0.read_exact_at(bytes, 0)
    }

    pub(super) fn write_head(&self, bytes: &[u8; HEAD_LEN]) -> io::Result<()> {
        self.0.write_all_at(bytes, 0)
    }

    pub(super) fn read(&self, bytes: &mut [u8], place: u64) -> io::Result<()> {
        self.0.read_exact_at(bytes, place)
    }

    pub(super) fn write(&self, bytes: &[u8], place: u64) -> io::Result<()> {
        self.0.write_all_at(bytes, place)
    }

    pub(super) fn release(&self, from: u64, now: Head) {
        let first = (DATA + from) / PAGE * PAGE;
        let last = (DATA + now.start) / PAGE * PAGE;
        if last > first {
            system::punch(&self.0, first, last - first);
        }
    }
}

fn done(result: libc::c_int) -> io::Result<()> {
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn held_bytes(store: &Store) -> u64 {
    use std::os::unix::fs::MetadataExt;

    store.0.metadata().expect("metadata").blocks() * 512
}
