use std::ffi::CStr;
use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::FileExt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::log_error;
use crate::session::lock;

const NAME: &CStr = c"trame-journal";
const MAGIC: u64 = u64::from_le_bytes(*b"trame-j1");
const HEAD_LEN: usize = 40;
const SLOT: u64 = 64 * 1024;
const DATA: u64 = 4 * SLOT;
const PAGE: u64 = 4096;
const CUT_SEARCH: usize = 64 * 1024;
pub(crate) const KEPT_BYTES: u64 = 4 << 20;
const SLACK: u64 = 256 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Head {
    start: u64,
    end: u64,
    slot: u64,
    prelude: u64,
}

impl Head {
    fn parse(bytes: &[u8; HEAD_LEN]) -> Option<Self> {
        let word = |index: usize| {
            let mut word = [0; 8];
            word.copy_from_slice(&bytes[index * 8..index * 8 + 8]);
            u64::from_le_bytes(word)
        };
        let head = Self {
            start: word(1),
            end: word(2),
            slot: word(3),
            prelude: word(4),
        };
        let fits = head
            .end
            .checked_sub(head.start)
            .is_some_and(|length| length <= KEPT_BYTES + SLACK);
        let placed = head.slot < 2 && head.prelude <= SLOT && head.end < u64::MAX / 4;
        (word(0) == MAGIC && fits && placed).then_some(head)
    }

    fn bytes(self) -> [u8; HEAD_LEN] {
        let mut bytes = [0; HEAD_LEN];
        let words = [MAGIC, self.start, self.end, self.slot, self.prelude];
        for (place, word) in bytes.as_chunks_mut::<8>().0.iter_mut().zip(words) {
            *place = word.to_le_bytes();
        }
        bytes
    }

    fn length(self) -> u64 {
        self.end - self.start
    }
}

pub struct Journal {
    file: File,
    turn: Mutex<()>,
    fed: AtomicU64,
    recording: AtomicBool,
}

struct Turn<'a>(&'a File);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        unsafe { libc::flock(self.0.as_raw_fd(), libc::LOCK_UN) };
    }
}

impl Journal {
    pub fn create() -> io::Result<Self> {
        let fd = unsafe { libc::memfd_create(NAME.as_ptr(), libc::MFD_CLOEXEC) };
        if fd == -1 {
            return Err(io::Error::last_os_error());
        }
        let journal = Self::over(File::from(unsafe { OwnedFd::from_raw_fd(fd) }));
        journal.write_head(Head::default())?;
        Ok(journal)
    }

    pub fn share(&self) -> io::Result<OwnedFd> {
        let path = format!("/proc/self/fd/{}", self.file.as_raw_fd());
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        Ok(file.into())
    }

    pub fn adopt(fd: OwnedFd) -> io::Result<Self> {
        let journal = Self::over(File::from(fd));
        let head = journal.head().ok_or(ErrorKind::InvalidData)?;
        journal.set_fed(head.end);
        Ok(journal)
    }

    fn over(file: File) -> Self {
        Self {
            file,
            turn: Mutex::new(()),
            fed: AtomicU64::new(0),
            recording: AtomicBool::new(true),
        }
    }

    pub fn fed(&self) -> u64 {
        self.fed.load(Ordering::Acquire)
    }

    pub fn set_fed(&self, end: u64) {
        self.fed.store(end, Ordering::Release);
    }

    pub fn set_recording(&self, recording: bool) {
        if self.recording.swap(recording, Ordering::AcqRel) == recording {
            return;
        }
        let head = self.change(|_, head| {
            head.start = head.end;
            head.prelude = 0;
            Ok(())
        });
        self.set_fed(head.map_or(0, |head| head.end));
    }

    pub fn record(&self, bytes: &[u8]) -> Option<u64> {
        if !self.recording.load(Ordering::Acquire) {
            return None;
        }
        let kept = self.change(|file, head| {
            file.write_all_at(bytes, DATA + head.end)?;
            head.end += bytes.len() as u64;
            if head.length() > KEPT_BYTES + SLACK {
                head.start = cut(file, head.end - KEPT_BYTES)?;
                head.prelude = 0;
            }
            Ok(())
        });
        kept.map(|head| head.end)
    }

    pub fn settle(&self, mark: u64, prelude: &[u8]) {
        self.change(|file, head| {
            if mark < head.start || mark > head.end || !self.recording.load(Ordering::Acquire) {
                return Ok(());
            }
            head.start = mark;
            head.prelude = 0;
            if prelude.len() as u64 <= SLOT {
                head.slot = 1 - head.slot;
                head.prelude = prelude.len() as u64;
                file.write_all_at(prelude, slot_place(head.slot))?;
            }
            Ok(())
        });
    }

    pub fn content(&self) -> Vec<u8> {
        let _own = lock(&self.turn);
        let _turn = self.wait_turn();
        let Some(head) = self.head() else {
            return Vec::new();
        };
        let prelude = head.prelude as usize;
        let mut bytes = vec![0; prelude + head.length() as usize];
        let read = self
            .file
            .read_exact_at(&mut bytes[..prelude], slot_place(head.slot))
            .and_then(|()| {
                self.file
                    .read_exact_at(&mut bytes[prelude..], DATA + head.start)
            });
        match read {
            Ok(()) => bytes,
            Err(error) => {
                log_error!("the recent terminal text could not be read: {error}");
                Vec::new()
            }
        }
    }

    fn change(&self, change: impl FnOnce(&File, &mut Head) -> io::Result<()>) -> Option<Head> {
        let _own = lock(&self.turn);
        let _turn = self.wait_turn();
        let before = self.head().unwrap_or_default();
        let mut after = before;
        change(&self.file, &mut after)
            .and_then(|()| self.write_head(after))
            .inspect_err(|error| log_error!("the recent terminal text was not kept: {error}"))
            .ok()?;
        self.release(before.start, after.start);
        Some(after)
    }

    fn wait_turn(&self) -> Turn<'_> {
        while unsafe { libc::flock(self.file.as_raw_fd(), libc::LOCK_EX) } == -1
            && io::Error::last_os_error().kind() == ErrorKind::Interrupted
        {}
        Turn(&self.file)
    }

    fn head(&self) -> Option<Head> {
        let mut bytes = [0; HEAD_LEN];
        self.file.read_exact_at(&mut bytes, 0).ok()?;
        Head::parse(&bytes)
    }

    fn write_head(&self, head: Head) -> io::Result<()> {
        self.file.write_all_at(&head.bytes(), 0)
    }

    fn release(&self, from: u64, to: u64) {
        let first = (DATA + from) / PAGE * PAGE;
        let last = (DATA + to) / PAGE * PAGE;
        if last > first {
            unsafe {
                libc::fallocate(
                    self.file.as_raw_fd(),
                    libc::FALLOC_FL_PUNCH_HOLE | libc::FALLOC_FL_KEEP_SIZE,
                    first as libc::off_t,
                    (last - first) as libc::off_t,
                )
            };
        }
    }
}

fn slot_place(slot: u64) -> u64 {
    SLOT * (1 + slot)
}

fn cut(file: &File, from: u64) -> io::Result<u64> {
    let mut bytes = vec![0; CUT_SEARCH];
    file.read_exact_at(&mut bytes, DATA + from)?;
    let line = bytes.iter().position(|byte| *byte == b'\n');
    Ok(from + line.map_or(0, |index| index as u64 + 1))
}

#[cfg(test)]
mod tests;
