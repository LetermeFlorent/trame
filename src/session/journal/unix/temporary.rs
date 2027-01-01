use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileExt, OpenOptionsExt};

use super::super::{DATA, Head, LARGEST, RING};
use super::done;
use crate::session::pty::fresh_tab;

const OWNER_ONLY: u32 = 0o600;

pub(super) fn create() -> io::Result<File> {
    let path = env::temp_dir().join(format!("trame-journal-{}", fresh_tab()));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(OWNER_ONLY)
        .open(&path)?;
    fs::remove_file(&path)?;
    Ok(file)
}

pub(super) fn share(file: &File) -> io::Result<File> {
    file.try_clone()
}

pub(super) fn lock(file: &File) -> io::Result<()> {
    turn(file, libc::F_WRLCK as _)
}

pub(super) fn unlock(file: &File) -> io::Result<()> {
    turn(file, libc::F_UNLCK as _)
}

fn turn(file: &File, kind: libc::c_short) -> io::Result<()> {
    let mut whole: libc::flock = unsafe { std::mem::zeroed() };
    whole.l_type = kind;
    whole.l_whence = libc::SEEK_SET as _;
    done(unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETLKW, &raw const whole) })
}

pub(super) fn read(file: &File, bytes: &mut [u8], place: u64) -> io::Result<()> {
    let (from, first) = span(bytes.len(), place, RING as usize)?;
    let (near, far) = bytes.split_at_mut(first);
    file.read_exact_at(near, from)?;
    file.read_exact_at(far, DATA)
}

pub(super) fn write(file: &File, bytes: &[u8], place: u64) -> io::Result<()> {
    let (to, first) = span(bytes.len(), place, LARGEST)?;
    let (near, far) = bytes.split_at(first);
    file.write_all_at(near, to)?;
    file.write_all_at(far, DATA)
}

pub(super) fn release(_: &File, _: u64, _: Head) {}

fn span(length: usize, place: u64, largest: usize) -> io::Result<(u64, usize)> {
    if length > largest {
        return Err(ErrorKind::InvalidInput.into());
    }
    let Some(offset) = place.checked_sub(DATA) else {
        return Ok((place, length));
    };
    let turned = offset % RING;
    Ok((DATA + turned, length.min((RING - turned) as usize)))
}
