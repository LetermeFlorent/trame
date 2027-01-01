use std::thread;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(20);
const STEP: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    pub id: u32,
    pub parent: u32,
}

#[cfg(target_os = "linux")]
pub fn running() -> Vec<Seen> {
    std::fs::read_dir("/proc")
        .expect("the processes are listed")
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().to_str()?.parse().ok()?;
            let stat = std::fs::read_to_string(entry.path().join("stat")).ok()?;
            let mut words = stat.rsplit_once(')')?.1.split_whitespace();
            let ended = words.next()? == "Z";
            let parent = words.next()?.parse().ok()?;
            (!ended).then_some(Seen { id, parent })
        })
        .collect()
}

#[cfg(all(unix, not(target_os = "linux")))]
pub fn running() -> Vec<Seen> {
    let told = std::process::Command::new("ps")
        .args(["-A", "-o", "pid=,ppid=,stat="])
        .output()
        .expect("ps answers");
    String::from_utf8_lossy(&told.stdout)
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let id = words.next()?.parse().ok()?;
            let parent = words.next()?.parse().ok()?;
            let ended = words.next()?.starts_with('Z');
            (!ended).then_some(Seen { id, parent })
        })
        .collect()
}

#[cfg(windows)]
pub fn running() -> Vec<Seen> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    assert_ne!(raw, INVALID_HANDLE_VALUE, "the processes are listed");
    let list = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut rows = Vec::new();
    let mut more = unsafe { Process32FirstW(list.as_raw_handle(), &mut entry) } != 0;
    while more {
        rows.push(Seen {
            id: entry.th32ProcessID,
            parent: entry.th32ParentProcessID,
        });
        more = unsafe { Process32NextW(list.as_raw_handle(), &mut entry) } != 0;
    }
    rows
}

pub fn is_alive(id: u32) -> bool {
    running().iter().any(|seen| seen.id == id)
}

pub fn parent_of(id: u32) -> Option<u32> {
    let seen = running().into_iter().find(|seen| seen.id == id)?;
    Some(seen.parent)
}

pub fn child_of(id: u32) -> Option<u32> {
    let seen = running().into_iter().find(|seen| seen.parent == id)?;
    Some(seen.id)
}

pub fn eventually<T>(check: impl Fn() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + WAIT;
    loop {
        let found = check();
        if found.is_some() || Instant::now() > deadline {
            return found;
        }
        thread::sleep(STEP);
    }
}

pub fn ends(id: u32) -> bool {
    eventually(|| (!is_alive(id)).then_some(())).is_some()
}
