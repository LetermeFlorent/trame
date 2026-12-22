use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use trame::files::{join_paths, quote_path};

const ALPHABET: &str = "ab9 é漢;&|<>()$`\"'\\!*?[]{}~#=%^\n\t-";
const SHELLS: [&str; 2] = ["/bin/sh", "/bin/bash"];

fn read_back(shell: &str, names: &[PathBuf]) -> Vec<u8> {
    let script = format!("printf '%s\\0' {}", join_paths(names));
    let output = Command::new(shell).arg("-c").arg(script).output();
    output.expect("a shell").stdout
}

fn expected(names: &[PathBuf]) -> Vec<u8> {
    let bytes = names.iter().map(|name| name.as_os_str().as_bytes());
    bytes.flat_map(|name| [name, b"\0"].concat()).collect()
}

fn check(names: &[PathBuf]) {
    for shell in SHELLS.iter().filter(|shell| PathBuf::from(shell).exists()) {
        let heard = read_back(shell, names);
        assert_eq!(
            String::from_utf8_lossy(&heard),
            String::from_utf8_lossy(&expected(names)),
            "{shell}"
        );
    }
}

#[test]
fn a_file_name_never_becomes_a_command() {
    let names = [
        "/tmp/a;echo hacked",
        "/tmp/$(echo hacked).png",
        "/tmp/two words `echo hacked`",
        "/tmp/it's \"fine\" & done",
        "/tmp/end\necho hacked\n",
        "/tmp/a!b",
        "/tmp/*",
        "",
    ];
    check(&names.map(PathBuf::from));
}

#[test]
fn everyday_names_stay_easy_to_read() {
    for (name, shown) in [
        ("/home/me/été-1.txt", "/home/me/été-1.txt"),
        ("/home/me/my file.txt", "\"/home/me/my file.txt\""),
        ("/home/me/it's (2).txt", "\"/home/me/it's (2).txt\""),
        ("/home/me/$HOME.txt", "'/home/me/$HOME.txt'"),
    ] {
        assert_eq!(quote_path(&PathBuf::from(name)), shown);
    }
}

#[test]
fn random_names_come_back_unchanged() {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let seed = now.as_nanos() as u64 | 1;
    println!("seed {seed}");
    let letters: Vec<char> = ALPHABET.chars().collect();
    let mut state = seed;
    let mut next = |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below as u64) as usize
    };
    let mut names = Vec::new();
    for _ in 0..800 {
        let length = next(24);
        let name: String = (0..length).map(|_| letters[next(letters.len())]).collect();
        names.push(PathBuf::from(format!("/{name}")));
    }
    check(&names);
}
