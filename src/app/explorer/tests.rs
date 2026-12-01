use std::fs;
use std::path::{Path, PathBuf};

use super::linux::{ENTRY, entry, register, registered, unregister};

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("trame-explorer-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    folder
}

fn indexer_installed() -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|folder| folder.join("update-desktop-database").is_file())
    })
}

#[test]
fn the_explorer_switch_adds_and_removes_the_folder_entry() {
    let folder = scratch("switch");
    let exe = Path::new("/home/someone/.local/bin/trame");
    assert!(!registered(&folder));
    register(&folder, exe).expect("register");
    assert!(registered(&folder));
    if indexer_installed() {
        let index = fs::read_to_string(folder.join("mimeinfo.cache")).expect("index");
        assert!(index.contains("inode/directory=io.github.LetermeFlorent.Trame.desktop;"));
    }
    let text = fs::read_to_string(folder.join(ENTRY)).expect("entry");
    assert!(text.contains("Exec=\"/home/someone/.local/bin/trame\" %F\n"));
    assert!(text.contains("MimeType=inode/directory;\n"));
    assert!(text.contains("StartupWMClass=io.github.LetermeFlorent.Trame\n"));
    unregister(&folder).expect("unregister");
    assert!(!registered(&folder) && !folder.join(ENTRY).exists());
    fs::remove_dir_all(&folder).expect("cleanup");
}

#[test]
fn the_explorer_switch_leaves_a_desktop_file_of_the_user_alone() {
    let folder = scratch("own");
    fs::create_dir_all(&folder).expect("folder");
    let own = "[Desktop Entry]\nType=Application\nName=mine\nExec=trame\n";
    fs::write(folder.join(ENTRY), own).expect("own entry");
    assert!(!registered(&folder));
    assert!(register(&folder, Path::new("/opt/trame")).is_err());
    unregister(&folder).expect("unregister");
    assert_eq!(fs::read_to_string(folder.join(ENTRY)).expect("kept"), own);
    fs::remove_dir_all(&folder).expect("cleanup");
}

#[test]
fn the_explorer_entry_quotes_odd_program_paths() {
    let text = entry(Path::new("/tmp/a b/$x\"`%\\y")).expect("entry");
    assert!(text.contains("Exec=\"/tmp/a b/\\\\$x\\\\\"\\\\`%%\\\\\\\\y\" %F\n"));
    assert!(entry(Path::new("/tmp/a\nb")).is_err());
}
