use std::io::{self, ErrorKind};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{self, null};
use std::sync::atomic::{AtomicU64, Ordering};

use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
    PAGE_READWRITE, UnmapViewOfFile,
};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, INFINITE, ReleaseMutex, WaitForSingleObject,
};

use super::{DATA, HEAD_LEN, Head, KEPT_BYTES, SLACK};

const CHOSEN: u64 = 0;
const ORIGIN: u64 = 8;
const HEADS: [u64; 2] = [64, 128];
const RING: u64 = KEPT_BYTES + 2 * SLACK;
const LARGEST: usize = SLACK as usize;

pub type Shared = [OwnedHandle; 2];

pub(super) struct Store {
    memory: OwnedHandle,
    turn: OwnedHandle,
    view: *mut u8,
}

unsafe impl Send for Store {}
unsafe impl Sync for Store {}

pub(super) struct Turn(HANDLE);

impl Drop for Turn {
    fn drop(&mut self) {
        unsafe { ReleaseMutex(self.0) };
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        let view = MEMORY_MAPPED_VIEW_ADDRESS {
            Value: self.view.cast(),
        };
        unsafe { UnmapViewOfFile(view) };
    }
}

impl Store {
    pub(super) fn create() -> io::Result<Self> {
        let memory = owned(unsafe {
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                null(),
                PAGE_READWRITE,
                0,
                (DATA + RING) as u32,
                null(),
            )
        })?;
        let turn = owned(unsafe { CreateMutexW(null(), 0, null()) })?;
        Self::adopt([memory, turn])
    }

    pub(super) fn share(&self) -> io::Result<Shared> {
        Ok([self.memory.try_clone()?, self.turn.try_clone()?])
    }

    pub(super) fn adopt([memory, turn]: Shared) -> io::Result<Self> {
        let length = (DATA + RING) as usize;
        let view =
            unsafe { MapViewOfFile(memory.as_raw_handle(), FILE_MAP_ALL_ACCESS, 0, 0, length) };
        if view.Value.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            memory,
            turn,
            view: view.Value.cast(),
        })
    }

    pub(super) fn wait_turn(&self) -> Turn {
        let turn = self.turn.as_raw_handle();
        unsafe { WaitForSingleObject(turn, INFINITE) };
        Turn(turn)
    }

    pub(super) fn read_head(&self, bytes: &mut [u8; HEAD_LEN]) -> io::Result<()> {
        let place = HEADS[self.chosen()];
        unsafe { ptr::copy_nonoverlapping(self.at(place), bytes.as_mut_ptr(), HEAD_LEN) };
        Ok(())
    }

    pub(super) fn write_head(&self, bytes: &[u8; HEAD_LEN]) -> io::Result<()> {
        let next = 1 - self.chosen();
        unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), self.at(HEADS[next]), HEAD_LEN) };
        self.word(CHOSEN).store(next as u64, Ordering::Release);
        Ok(())
    }

    pub(super) fn read(&self, bytes: &mut [u8], place: u64) -> io::Result<()> {
        let (from, first) = self.span(bytes.len(), place, RING as usize)?;
        let (near, far) = bytes.split_at_mut(first);
        unsafe {
            ptr::copy_nonoverlapping(from, near.as_mut_ptr(), near.len());
            ptr::copy_nonoverlapping(self.at(DATA), far.as_mut_ptr(), far.len());
        }
        Ok(())
    }

    pub(super) fn write(&self, bytes: &[u8], place: u64) -> io::Result<()> {
        let (to, first) = self.span(bytes.len(), place, LARGEST)?;
        let (near, far) = bytes.split_at(first);
        unsafe {
            ptr::copy_nonoverlapping(near.as_ptr(), to, near.len());
            ptr::copy_nonoverlapping(far.as_ptr(), self.at(DATA), far.len());
        }
        Ok(())
    }

    pub(super) fn release(&self, _: u64, now: Head) {
        if now.length() == 0 {
            self.word(ORIGIN).store(now.end, Ordering::Release);
        }
    }

    fn span(&self, length: usize, place: u64, largest: usize) -> io::Result<(*mut u8, usize)> {
        if length > largest {
            return Err(ErrorKind::InvalidInput.into());
        }
        let Some(offset) = place.checked_sub(DATA) else {
            let fits = place + length as u64 <= DATA;
            return match fits {
                true => Ok((self.at(place), length)),
                false => Err(ErrorKind::InvalidInput.into()),
            };
        };
        let origin = self.word(ORIGIN).load(Ordering::Acquire);
        let turned = offset.wrapping_sub(origin) % RING;
        let before_end = (RING - turned) as usize;
        Ok((self.at(DATA + turned), length.min(before_end)))
    }

    fn chosen(&self) -> usize {
        (self.word(CHOSEN).load(Ordering::Acquire) & 1) as usize
    }

    fn word(&self, place: u64) -> &AtomicU64 {
        unsafe { AtomicU64::from_ptr(self.at(place).cast()) }
    }

    fn at(&self, place: u64) -> *mut u8 {
        debug_assert!(place < DATA + RING);
        unsafe { self.view.add(place as usize) }
    }
}

fn owned(handle: HANDLE) -> io::Result<OwnedHandle> {
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}
