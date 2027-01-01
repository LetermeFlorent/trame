use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{
    ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};

use super::owner::{OnlyMe, is_mine};
use crate::utf16::wide;

const ONE_CLIENT: u32 = 1;
const BUFFER: u32 = 64 * 1024;

pub(super) fn open(address: &Path) -> io::Result<OwnedHandle> {
    let guard = OnlyMe::new()?;
    let handle = unsafe {
        CreateNamedPipeW(
            wide(address.as_os_str()).as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            ONE_CLIENT,
            BUFFER,
            BUFFER,
            0,
            &guard.attributes(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

pub(super) fn knock(address: &Path) -> io::Result<File> {
    let pipe = OpenOptions::new()
        .read(true)
        .write(true)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(address)?;
    if !is_mine(&pipe)? {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(pipe)
}

pub(super) fn is_busy(error: &io::Error) -> bool {
    error.raw_os_error() == Some(ERROR_PIPE_BUSY.cast_signed())
        || error.kind() == ErrorKind::BrokenPipe
}

pub(super) fn turn_away(door: &File) {
    unsafe { DisconnectNamedPipe(door.as_raw_handle()) };
}

pub(super) fn next_visitor(door: &File) -> io::Result<()> {
    loop {
        if unsafe { ConnectNamedPipe(door.as_raw_handle(), null_mut()) } != 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        match error.raw_os_error().map(i32::cast_unsigned) {
            Some(ERROR_PIPE_CONNECTED) => return Ok(()),
            Some(ERROR_NO_DATA) => turn_away(door),
            _ => return Err(error),
        }
    }
}
