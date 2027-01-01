use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{FILETIME, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess,
    WaitForSingleObject,
};

use super::process::Process;

const FRESH: Duration = Duration::from_secs(1);
const GRACE: Duration = Duration::from_millis(500);
const TICKS_PER_SECOND: u64 = 10_000_000;
const HEADER_LIMIT: u64 = 4096;
const HEADER_AT: usize = 0x3c;
const SUBSYSTEM_AT: usize = 92;
const CONSOLE_PROGRAM: u16 = 3;
const LONGEST_PATH: usize = 32_768;
const CONSOLE_HOSTS: [&str; 2] = ["conhost.exe", "OpenConsole.exe"];

pub(super) struct Closing {
    shell: OwnedHandle,
    id: u32,
    since: u64,
}

impl Closing {
    pub(super) fn of(shell: &Process) -> Option<Self> {
        if has_ended(&shell.handle, Duration::ZERO) {
            return None;
        }
        Some(Self {
            shell: shell.handle.try_clone().ok()?,
            id: shell.id,
            since: now().saturating_sub(FRESH.as_secs() * TICKS_PER_SECOND),
        })
    }

    pub(super) fn end_newborns(self) {
        has_ended(&self.shell, GRACE);
        let deadline = Instant::now() + GRACE;
        for (id, program) in self.newborns() {
            let left = deadline.saturating_duration_since(Instant::now());
            if !has_ended(&program, left) && !has_own_console(id) {
                unsafe { TerminateProcess(program.as_raw_handle(), 1) };
            }
        }
    }

    fn newborns(&self) -> Vec<(u32, OwnedHandle)> {
        let rows = rows();
        let mut family = vec![self.id];
        let mut found = Vec::new();
        let mut next = 0;
        while let Some(&parent) = family.get(next) {
            next += 1;
            for row in rows.iter().filter(|row| row.parent == parent) {
                if family.contains(&row.id) {
                    continue;
                }
                let Some(program) = open(row.id) else {
                    continue;
                };
                if born(&program).is_none_or(|born| born < self.since) {
                    continue;
                }
                family.push(row.id);
                if image(&program).is_some_and(|path| is_console_program(&path)) {
                    found.push((row.id, program));
                }
            }
        }
        found
    }
}

fn has_ended(process: &OwnedHandle, limit: Duration) -> bool {
    let limit = limit.as_millis() as u32;
    unsafe { WaitForSingleObject(process.as_raw_handle(), limit) == WAIT_OBJECT_0 }
}

fn has_own_console(id: u32) -> bool {
    rows()
        .iter()
        .any(|row| row.parent == id && row.is_console_host)
}

pub(super) fn is_console_program(path: &Path) -> bool {
    subsystem(path).is_ok_and(|kind| kind == Some(CONSOLE_PROGRAM))
}

fn subsystem(path: &Path) -> io::Result<Option<u16>> {
    let mut head = Vec::new();
    File::open(path)?
        .take(HEADER_LIMIT)
        .read_to_end(&mut head)?;
    let at = head.get(HEADER_AT..HEADER_AT + 4);
    let Some(at) = at.and_then(|bytes| bytes.try_into().ok()) else {
        return Ok(None);
    };
    let at = u32::from_le_bytes(at) as usize;
    let Some(header) = head.get(at..).filter(|rest| rest.starts_with(b"PE\0\0")) else {
        return Ok(None);
    };
    let kind = header.get(SUBSYSTEM_AT..SUBSYSTEM_AT + 2);
    Ok(kind
        .and_then(|bytes| bytes.try_into().ok())
        .map(u16::from_le_bytes))
}

fn open(id: u32) -> Option<OwnedHandle> {
    let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE;
    let raw = unsafe { OpenProcess(access, 0, id) };
    (!raw.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(raw) })
}

fn image(process: &OwnedHandle) -> Option<PathBuf> {
    let mut path = vec![0; LONGEST_PATH];
    let mut length = path.len() as u32;
    let told = unsafe {
        QueryFullProcessImageNameW(
            process.as_raw_handle(),
            PROCESS_NAME_WIN32,
            path.as_mut_ptr(),
            &mut length,
        )
    };
    let path = path.get(..length as usize).filter(|_| told != 0)?;
    Some(PathBuf::from(OsString::from_wide(path)))
}

fn born(process: &OwnedHandle) -> Option<u64> {
    let mut times = [FILETIME::default(); 4];
    let [created, ended, kernel, user] = &mut times;
    let told = unsafe { GetProcessTimes(process.as_raw_handle(), created, ended, kernel, user) };
    (told != 0).then(|| ticks(times[0]))
}

fn now() -> u64 {
    let mut time = FILETIME::default();
    unsafe { GetSystemTimeAsFileTime(&mut time) };
    ticks(time)
}

fn ticks(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

struct Row {
    id: u32,
    parent: u32,
    is_console_host: bool,
}

fn rows() -> Vec<Row> {
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if raw == INVALID_HANDLE_VALUE {
        return Vec::new();
    }
    let list = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut rows = Vec::new();
    let mut more = unsafe { Process32FirstW(list.as_raw_handle(), &mut entry) } != 0;
    while more {
        let name = entry.szExeFile.split(|&unit| unit == 0).next();
        let name = String::from_utf16_lossy(name.unwrap_or_default());
        rows.push(Row {
            id: entry.th32ProcessID,
            parent: entry.th32ParentProcessID,
            is_console_host: CONSOLE_HOSTS
                .iter()
                .any(|host| name.eq_ignore_ascii_case(host)),
        });
        more = unsafe { Process32NextW(list.as_raw_handle(), &mut entry) } != 0;
    }
    rows
}
