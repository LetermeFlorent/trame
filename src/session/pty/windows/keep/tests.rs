use std::env;
use std::fs::File;
use std::io::ErrorKind;
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_PIPE_BUSY, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1,
    SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION};

use super::owner::is_mine;
use super::wire::{HANDLES, Hello, Word};
use super::{PIPES, PREFIX, door};
use crate::session::pty::{PtySize, fresh_tab};

const SOON: Duration = Duration::from_millis(50);
const WAIT: Duration = Duration::from_secs(5);
const WINDOWS: u32 = 3;

fn address() -> PathBuf {
    PathBuf::from(format!("{PIPES}{PREFIX}test-{}", fresh_tab()))
}

fn rule_of(pipe: &OwnedHandle) -> String {
    let asked = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
    let (mut descriptor, mut text, mut length) = (null_mut(), null_mut(), 0);
    unsafe {
        let error = GetSecurityInfo(
            pipe.as_raw_handle(),
            SE_KERNEL_OBJECT,
            asked,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        );
        assert_eq!(error, 0);
        let told = ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor,
            SDDL_REVISION_1,
            asked,
            &mut text,
            &mut length,
        );
        assert_ne!(told, 0);
        let units = std::slice::from_raw_parts(text, length as usize);
        let rule = String::from_utf16_lossy(units);
        LocalFree(text.cast());
        LocalFree(descriptor);
        rule.trim_end_matches('\0').to_owned()
    }
}

#[test]
fn only_the_same_user_is_let_in() {
    let pipe = door::open(&address()).expect("a door");
    let rule = rule_of(&pipe);
    let (owner, rights) = rule
        .strip_prefix("O:")
        .and_then(|rule| rule.split_once("D:P"))
        .expect("an owner and a protected list");
    assert_eq!(rights, format!("(A;;FA;;;{owner})"));
    assert!(is_mine(&pipe).expect("an owner"));
}

#[test]
fn a_door_held_by_someone_else_is_not_trusted() {
    let root = env::var_os("SystemRoot").expect("a Windows folder");
    let theirs = Path::new(&root).join(r"System32\cmd.exe");
    let theirs = File::open(theirs).expect("a file of Windows");
    assert!(!is_mine(&theirs).expect("an owner"));
}

#[test]
fn a_door_opens_once_and_lets_one_window_in() {
    let address = address();
    let _pipe = door::open(&address).expect("a door");
    let second = door::open(&address).expect_err("the name is taken");
    let taken = [ERROR_ACCESS_DENIED, ERROR_PIPE_BUSY].map(|code| Some(code.cast_signed()));
    assert!(taken.contains(&second.raw_os_error()), "{second}");
    let _window = door::knock(&address).expect("the first window");
    let refused = door::knock(&address).expect_err("the second window");
    assert!(door::is_busy(&refused), "{refused}");
}

#[test]
fn a_silent_or_strange_keeper_is_given_up() {
    let address = address();
    let pipe = File::from(door::open(&address).expect("a door"));
    let window = door::knock(&address).expect("a window");
    let silent = Hello::receive(&window, SOON).expect_err("nothing said");
    assert_eq!(silent.kind(), ErrorKind::TimedOut);
    for _ in 0..2 * HANDLES {
        Word::Close.send(&pipe).expect("strange words");
    }
    let strange = Hello::receive(&window, SOON).expect_err("not a hello");
    assert_eq!(strange.kind(), ErrorKind::InvalidData);
}

fn hello_from(keeper: u32) -> Hello {
    Hello {
        keeper,
        shell: 2,
        size: PtySize::new(24, 80),
        handles: [9; HANDLES],
    }
}

fn knock_until_free(address: &Path) -> File {
    let deadline = Instant::now() + WAIT;
    loop {
        match door::knock(address) {
            Err(error) if door::is_busy(&error) && Instant::now() < deadline => thread::yield_now(),
            knocked => return knocked.expect("a window"),
        }
    }
}

#[test]
fn the_door_serves_one_window_after_the_other() {
    let address = address();
    let pipe = File::from(door::open(&address).expect("a door"));
    let keeper = thread::spawn(move || {
        for turn in 1..=WINDOWS {
            door::next_visitor(&pipe).expect("a visitor");
            hello_from(turn).send(&pipe).expect("greeted");
            assert_eq!(Word::receive(&pipe).expect("a word"), Word::Close);
            assert!(Word::receive(&pipe).is_err());
            door::turn_away(&pipe);
        }
    });
    for turn in 1..=WINDOWS {
        let window = knock_until_free(&address);
        let hello = Hello::receive(&window, WAIT).expect("a hello");
        assert_eq!(hello, hello_from(turn));
        Word::Close.send(&window).expect("told");
    }
    keeper.join().expect("the keeper served them all");
}
