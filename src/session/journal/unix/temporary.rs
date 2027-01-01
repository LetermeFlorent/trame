use std::env;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;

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

#[cfg(target_vendor = "apple")]
pub(super) fn punch(file: &File, from: u64, length: u64) {
    let hole = libc::fpunchhole_t {
        fp_flags: 0,
        reserved: 0,
        fp_offset: from as libc::off_t,
        fp_length: length as libc::off_t,
    };
    unsafe { libc::fcntl(file.as_raw_fd(), libc::F_PUNCHHOLE, &raw const hole) };
}

#[cfg(not(target_vendor = "apple"))]
pub(super) fn punch(_: &File, _: u64, _: u64) {}
