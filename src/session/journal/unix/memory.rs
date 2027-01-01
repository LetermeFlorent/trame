use std::ffi::CStr;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::FileExt;

use super::super::{DATA, Head};
use super::done;

const NAME: &CStr = c"trame-journal";
const PAGE: u64 = 4096;

pub(super) fn create() -> io::Result<File> {
    let fd = unsafe { libc::memfd_create(NAME.as_ptr(), libc::MFD_CLOEXEC) };
    done(fd)?;
    Ok(File::from(unsafe { OwnedFd::from_raw_fd(fd) }))
}

pub(super) fn share(file: &File) -> io::Result<File> {
    let path = format!("/proc/self/fd/{}", file.as_raw_fd());
    OpenOptions::new().read(true).write(true).open(path)
}

pub(super) fn lock(file: &File) -> io::Result<()> {
    done(unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) })
}

pub(super) fn unlock(file: &File) -> io::Result<()> {
    done(unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_UN) })
}

pub(super) fn read(file: &File, bytes: &mut [u8], place: u64) -> io::Result<()> {
    file.read_exact_at(bytes, place)
}

pub(super) fn write(file: &File, bytes: &[u8], place: u64) -> io::Result<()> {
    file.write_all_at(bytes, place)
}

pub(super) fn release(file: &File, from: u64, now: Head) {
    let first = (DATA + from) / PAGE * PAGE;
    let last = (DATA + now.start) / PAGE * PAGE;
    if last > first {
        punch(file, first, last - first);
    }
}

fn punch(file: &File, from: u64, length: u64) {
    unsafe {
        libc::fallocate(
            file.as_raw_fd(),
            libc::FALLOC_FL_PUNCH_HOLE | libc::FALLOC_FL_KEEP_SIZE,
            from as libc::off_t,
            length as libc::off_t,
        )
    };
}
