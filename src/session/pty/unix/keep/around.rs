use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::SUFFIX;
use crate::session::pty::{KEEP_FLAG, valid_tab};

const DEEPEST: usize = 64;

pub fn around() -> Option<String> {
    let mut process = std::process::id();
    for _ in 0..DEEPEST {
        process = parent_in(&fs::read(format!("/proc/{process}/stat")).ok()?)?;
        let command = fs::read(format!("/proc/{process}/cmdline")).ok()?;
        if let Some(name) = kept_in(&command) {
            return Some(name);
        }
    }
    None
}

fn parent_in(stat: &[u8]) -> Option<u32> {
    let after = stat.iter().rposition(|byte| *byte == b')')?;
    let rest = std::str::from_utf8(&stat[after + 1..]).ok()?;
    let parent = rest.split_ascii_whitespace().nth(1)?.parse().ok()?;
    (parent != 0).then_some(parent)
}

fn kept_in(command: &[u8]) -> Option<String> {
    let mut words = command.split(|byte| *byte == 0).skip(1);
    words.next().filter(|word| *word == KEEP_FLAG.as_bytes())?;
    let socket = Path::new(OsStr::from_bytes(words.next()?));
    let name = socket.file_name()?.to_str()?.strip_suffix(SUFFIX)?;
    valid_tab(name).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parent_is_read_whatever_the_program_is_called() {
        assert_eq!(parent_in(b"12 (trame) S 7 12 12 0"), Some(7));
        assert_eq!(parent_in(b"12 (a) R 9 (\xff) S 7 12 12 0"), Some(7));
        assert_eq!(parent_in(b"1 (init) S 0 1 1 0"), None);
        assert_eq!(parent_in(b"12 (trame) S"), None);
        assert_eq!(parent_in(b""), None);
    }

    #[test]
    fn only_a_keeper_names_its_tab() {
        let kept = |command: &[u8]| kept_in(command);
        assert_eq!(
            kept(b"/usr/bin/trame\0--keep-session\0/home/me/live/1a-2b-0.sock\x0024\x0080\0"),
            Some("1a-2b-0".to_owned())
        );
        for other in [
            &b""[..],
            b"trame",
            b"trame\0--keep-session",
            b"trame\0--keep-session\0/home/me/live/../x.sock\0",
            b"trame\0--keep-session\0/home/me/live/1a-2b-0\0",
            b"rg\0-e\0--keep-session\0/home/me/live/1a-2b-0.sock\0",
            b"trame\0--help\0/home/me/live/1a-2b-0.sock\0",
        ] {
            assert_eq!(kept(other), None, "{}", String::from_utf8_lossy(other));
        }
    }
}
