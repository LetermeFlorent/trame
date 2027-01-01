use std::fs;
use std::path::PathBuf;

use trame::host::update::replace::swap::{remove_leftover, replace, sibling};
use trame::session::pty::keep_sessions;

use super::process::eventually;
use super::window::{PROGRAM, Window, folder, told_path};

const OLD_NAMES: [&str; 2] = [".old", ".2.old"];

pub fn update_twice() {
    let home = told_path().with_extension("home");
    fs::create_dir_all(&home).expect("a folder");
    let program = home.join("trame.exe");
    fs::copy(PROGRAM, &program).expect("an installed program");
    keep_sessions(program.clone(), folder());
    let mut windows = Vec::new();
    for _ in OLD_NAMES {
        let mut window = Window::open();
        assert!(window.spawned.pty.live().is_some());
        window.compute(51, 1031);
        windows.push(window);
        let fresh = home.join("trame.exe.new");
        fs::copy(PROGRAM, &fresh).expect("a new version");
        replace(&program, &fresh).expect("the update goes through");
    }
    for window in &mut windows {
        window.compute(53, 1033);
    }
    drop(windows);
    remove_leftover(&program);
    let left = || -> Vec<PathBuf> {
        let old = OLD_NAMES.map(|name| sibling(&program, name));
        old.into_iter().filter(|old| old.exists()).collect()
    };
    let clean = eventually(|| left().is_empty().then_some(()));
    assert!(clean.is_some(), "still there: {:?}", left());
    fs::remove_dir_all(home).expect("nothing holds the folder");
}
