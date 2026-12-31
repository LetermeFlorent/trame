use std::env;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Command;

const PACKAGED: &str =
    include_str!("../../../packaging/linux/io.github.LetermeFlorent.Trame.desktop");
pub const ENTRY: &str = "io.github.LetermeFlorent.Trame.desktop";
const PART_SUFFIX: &str = ".part";
const PACKAGED_EXEC: &str = "Exec=trame %F";
const FOLDERS: &str = "MimeType=inode/directory;";
const OWNED: &str = "X-Trame-Folder-Menu=true";
const DATA_HOME: &str = "XDG_DATA_HOME";
const DEFAULT_DATA_HOME: [&str; 2] = [".local", "share"];
const APPLICATIONS: &str = "applications";
const ESCAPED: [char; 3] = ['"', '`', '$'];
const INDEXER: &str = "update-desktop-database";

pub fn menu_installed() -> bool {
    applications().is_some_and(|folder| registered(&folder))
}

pub fn set_menu(on: bool, _label: &str) -> io::Result<()> {
    let folder =
        applications().ok_or_else(|| io::Error::other("no folder for your own applications"))?;
    match on {
        true => register(&folder, &trame::host::program::place()?),
        false => unregister(&folder),
    }
}

fn applications() -> Option<PathBuf> {
    let data = env::var_os(DATA_HOME)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            let home = PathBuf::from(env::var_os("HOME")?);
            Some(
                DEFAULT_DATA_HOME
                    .iter()
                    .fold(home, |path, part| path.join(part)),
            )
        })?;
    Some(data.join(APPLICATIONS))
}

pub fn registered(folder: &Path) -> bool {
    fs::read_to_string(folder.join(ENTRY)).is_ok_and(|text| text.lines().any(|line| line == OWNED))
}

pub fn register(folder: &Path, exe: &Path) -> io::Result<()> {
    let target = folder.join(ENTRY);
    if target.exists() && !registered(folder) {
        return Err(io::Error::new(
            ErrorKind::AlreadyExists,
            format!("{} is your own and stays as it is", target.display()),
        ));
    }
    let text = entry(exe)?;
    fs::create_dir_all(folder)?;
    let part = folder.join(format!("{ENTRY}{PART_SUFFIX}"));
    let written = fs::write(&part, text).and_then(|()| fs::rename(&part, &target));
    if written.is_err() {
        let _ = fs::remove_file(&part);
    }
    written.and_then(|()| index(folder))
}

pub fn unregister(folder: &Path) -> io::Result<()> {
    match registered(folder) {
        true => fs::remove_file(folder.join(ENTRY)).and_then(|()| index(folder)),
        false => Ok(()),
    }
}

fn index(folder: &Path) -> io::Result<()> {
    let status = match Command::new(INDEXER).arg(folder).status() {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        status => status?,
    };
    match status.success() {
        true => Ok(()),
        false => Err(io::Error::other(format!("{INDEXER} stopped ({status})"))),
    }
}

pub fn entry(exe: &Path) -> io::Result<String> {
    let exe = exe
        .to_str()
        .filter(|exe| !exe.contains(['\n', '\r']))
        .ok_or_else(|| io::Error::other("this program path cannot go in a desktop file"))?;
    let exec = format!("Exec={} %F\n{FOLDERS}\n{OWNED}", quoted(exe));
    Ok(PACKAGED.replacen(PACKAGED_EXEC, &exec, 1))
}

fn quoted(exe: &str) -> String {
    let mut quoted = String::from('"');
    for letter in exe.chars() {
        match letter {
            '\\' => quoted.push_str(r"\\\\"),
            '%' => quoted.push_str("%%"),
            letter if ESCAPED.contains(&letter) => {
                quoted.push_str(r"\\");
                quoted.push(letter);
            }
            letter => quoted.push(letter),
        }
    }
    quoted.push('"');
    quoted
}
