#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
use unix as platform;
#[cfg(windows)]
use windows as platform;

use std::io::{self, ErrorKind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::log_error;
use crate::session::lock;
pub use platform::Shared;
use platform::Store;

const MAGIC: u64 = u64::from_le_bytes(*b"trame-j1");
const HEAD_LEN: usize = 40;
const SLOT: u64 = 64 * 1024;
const DATA: u64 = 4 * SLOT;
const CUT_SEARCH: usize = 64 * 1024;
pub(crate) const KEPT_BYTES: u64 = 4 << 20;
const SLACK: u64 = 256 * 1024;
#[cfg(not(any(target_os = "linux", target_os = "android")))]
const RING: u64 = KEPT_BYTES + 2 * SLACK;
#[cfg(not(any(target_os = "linux", target_os = "android")))]
const LARGEST: usize = SLACK as usize;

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
    store: Store,
    turn: Mutex<()>,
    fed: AtomicU64,
    recording: AtomicBool,
}

impl Journal {
    pub fn create() -> io::Result<Self> {
        let journal = Self::over(Store::create()?);
        journal.write_head(Head::default())?;
        Ok(journal)
    }

    pub fn share(&self) -> io::Result<Shared> {
        self.store.share()
    }

    pub fn adopt(shared: Shared) -> io::Result<Self> {
        let journal = Self::over(Store::adopt(shared)?);
        let head = journal.head().ok_or(ErrorKind::InvalidData)?;
        journal.set_fed(head.end);
        Ok(journal)
    }

    fn over(store: Store) -> Self {
        Self {
            store,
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
        let kept = self.change(|store, head| {
            store.write(bytes, DATA + head.end)?;
            head.end += bytes.len() as u64;
            if head.length() > KEPT_BYTES + SLACK {
                head.start = cut(store, head.end - KEPT_BYTES)?;
                head.prelude = 0;
            }
            Ok(())
        });
        kept.map(|head| head.end)
    }

    pub fn settle(&self, mark: u64, prelude: &[u8]) {
        self.change(|store, head| {
            if mark < head.start || mark > head.end || !self.recording.load(Ordering::Acquire) {
                return Ok(());
            }
            head.start = mark;
            head.prelude = 0;
            if prelude.len() as u64 <= SLOT {
                head.slot = 1 - head.slot;
                head.prelude = prelude.len() as u64;
                store.write(prelude, slot_place(head.slot))?;
            }
            Ok(())
        });
    }

    pub fn content(&self) -> Vec<u8> {
        let _own = lock(&self.turn);
        let _turn = self.store.wait_turn();
        let Some(head) = self.head() else {
            return Vec::new();
        };
        let prelude = head.prelude as usize;
        let mut bytes = vec![0; prelude + head.length() as usize];
        let read = self
            .store
            .read(&mut bytes[..prelude], slot_place(head.slot))
            .and_then(|()| self.store.read(&mut bytes[prelude..], DATA + head.start));
        match read {
            Ok(()) => bytes,
            Err(error) => {
                log_error!("the recent terminal text could not be read: {error}");
                Vec::new()
            }
        }
    }

    fn change(&self, change: impl FnOnce(&Store, &mut Head) -> io::Result<()>) -> Option<Head> {
        let _own = lock(&self.turn);
        let _turn = self.store.wait_turn();
        let before = self.head().unwrap_or_default();
        let mut after = before;
        change(&self.store, &mut after)
            .and_then(|()| self.write_head(after))
            .inspect_err(|error| log_error!("the recent terminal text was not kept: {error}"))
            .ok()?;
        self.store.release(before.start, after);
        Some(after)
    }

    fn head(&self) -> Option<Head> {
        let mut bytes = [0; HEAD_LEN];
        self.store.read_head(&mut bytes).ok()?;
        Head::parse(&bytes)
    }

    fn write_head(&self, head: Head) -> io::Result<()> {
        self.store.write_head(&head.bytes())
    }
}

fn slot_place(slot: u64) -> u64 {
    SLOT * (1 + slot)
}

fn cut(store: &Store, from: u64) -> io::Result<u64> {
    let mut bytes = vec![0; CUT_SEARCH];
    store.read(&mut bytes, DATA + from)?;
    let line = bytes.iter().position(|byte| *byte == b'\n');
    Ok(from + line.map_or(0, |index| index as u64 + 1))
}

#[cfg(test)]
mod tests;
