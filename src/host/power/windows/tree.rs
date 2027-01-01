use std::collections::{HashMap, VecDeque};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::{FILETIME, HANDLE, INVALID_HANDLE_VALUE, STILL_ACTIVE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetExitCodeProcess, GetProcessTimes, OpenProcess,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
};

pub struct Member {
    pub id: u32,
    pub parent: u32,
    pub born: u64,
    pub handle: OwnedHandle,
}

pub fn descendants(
    shells: &[(u32, bool)],
    saved: impl IntoIterator<Item = (u32, u64, HANDLE)>,
) -> (u64, Vec<Member>) {
    let taken = now();
    let pairs = snapshot();
    let own = unsafe { GetCurrentProcessId() };
    let Some(own_born) = born_of(unsafe { GetCurrentProcess() }) else {
        return (taken, Vec::new());
    };
    let exited = saved
        .into_iter()
        .filter(|&(id, _, handle)| {
            has_exited(handle) || pairs.iter().all(|&(alive, _)| alive != id)
        })
        .map(|(id, since, _)| (id, since));
    let keepers = parents_of(shells, &pairs);
    let mut born: HashMap<u32, u64> = exited.chain(keepers).chain([(own, own_born)]).collect();
    let mut queue: VecDeque<u32> = born.keys().copied().collect();
    let mut members = Vec::new();
    while let Some(parent) = queue.pop_front() {
        let parent_born = born[&parent];
        for &(id, _) in pairs.iter().filter(|(_, of)| *of == parent) {
            if born.contains_key(&id) {
                continue;
            }
            let Some((handle, child_born)) =
                known(id).filter(|(_, at)| (parent_born..=taken).contains(at))
            else {
                continue;
            };
            born.insert(id, child_born);
            queue.push_back(id);
            members.push(Member {
                id,
                parent,
                born: child_born,
                handle,
            });
        }
    }
    (taken, members)
}

fn parents_of(shells: &[(u32, bool)], pairs: &[(u32, u32)]) -> impl Iterator<Item = (u32, u64)> {
    pairs
        .iter()
        .filter(|&&(id, _)| shells.iter().any(|&(shell, _)| shell == id))
        .filter_map(|&(_, parent)| Some((parent, known(parent)?.1)))
}

fn now() -> u64 {
    let mut time = FILETIME::default();
    unsafe { GetSystemTimePreciseAsFileTime(&mut time) };
    time_of(time)
}

fn time_of(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

fn snapshot() -> Vec<(u32, u32)> {
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if raw == INVALID_HANDLE_VALUE {
        return Vec::new();
    }
    let snapshot = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut pairs = Vec::new();
    let mut found = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) } != 0;
    while found {
        pairs.push((entry.th32ProcessID, entry.th32ParentProcessID));
        found = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) } != 0;
    }
    pairs
}

fn open(id: u32) -> Option<OwnedHandle> {
    let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION;
    let raw = unsafe { OpenProcess(access, 0, id) };
    (!raw.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(raw) })
}

fn known(id: u32) -> Option<(OwnedHandle, u64)> {
    let handle = open(id)?;
    let born = born_of(handle.as_raw_handle())?;
    Some((handle, born))
}

fn has_exited(process: HANDLE) -> bool {
    let mut code = 0;
    let read = unsafe { GetExitCodeProcess(process, &mut code) } != 0;
    read && code != STILL_ACTIVE.cast_unsigned()
}

fn born_of(process: HANDLE) -> Option<u64> {
    let mut times = [FILETIME::default(); 4];
    let [created, exited, kernel, user] = &mut times;
    let done = unsafe { GetProcessTimes(process, created, exited, kernel, user) } != 0;
    done.then(|| time_of(times[0]))
}
