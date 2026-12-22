use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::{MAX_TEXT, TextFile};

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("trame-text-{}-{name}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn overwrite(path: &Path, text: &str, age: u64) {
    fs::write(path, text).unwrap();
    let file = fs::OpenOptions::new().write(true).open(path).unwrap();
    let when = SystemTime::now() + Duration::from_secs(age);
    file.set_modified(when).unwrap();
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_change_made_elsewhere_is_never_lost() {
    let folder = folder("conflict");
    let path = folder.join("notes.txt");
    fs::write(&path, "start").unwrap();
    let (mut first, _) = TextFile::load(&path).unwrap();
    let (mut second, _) = TextFile::load(&path).unwrap();
    assert_eq!(first.save("from the first").unwrap(), None);
    let kept = second.save("from the second").unwrap().expect("a copy");
    assert_eq!(fs::read_to_string(&path).unwrap(), "from the second");
    assert_eq!(fs::read_to_string(&kept).unwrap(), "from the first");
    assert_eq!(kept, folder.join("notes.other-version-1.txt"));
    let kept = first.save("again").unwrap().expect("a second copy");
    assert_eq!(kept, folder.join("notes.other-version-2.txt"));
    assert_eq!(fs::read_to_string(&kept).unwrap(), "from the second");
    assert_eq!(first.save("again and again").unwrap(), None);
    assert_eq!(names(&folder).len(), 3);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_touched_or_identical_file_makes_no_copy() {
    let folder = folder("touched");
    let path = folder.join("notes");
    fs::write(&path, "same").unwrap();
    let (mut file, _) = TextFile::load(&path).unwrap();
    overwrite(&path, "same", 100);
    assert!(file.may_have_changed());
    assert_eq!(file.reload().unwrap(), None);
    assert!(!file.may_have_changed());
    overwrite(&path, "same", 200);
    assert_eq!(file.save("mine").unwrap(), None);
    overwrite(&path, "next", 300);
    assert_eq!(file.save("next").unwrap(), None);
    assert_eq!(names(&folder), ["notes"]);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_change_made_elsewhere_is_read_again() {
    let folder = folder("reload");
    let path = folder.join("notes.txt");
    fs::write(&path, "").unwrap();
    let (mut file, loaded) = TextFile::load(&path).unwrap();
    assert!(loaded.editable && loaded.text.is_empty());
    assert_eq!(file.reload().unwrap(), None);
    overwrite(&path, "new", 100);
    assert_eq!(file.reload().unwrap().unwrap().text, "new");
    fs::remove_file(&path).unwrap();
    assert!(!file.may_have_changed());
    assert_eq!(file.save("back").unwrap(), None);
    assert_eq!(fs::read_to_string(&path).unwrap(), "back");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_change_in_the_same_instant_is_never_missed() {
    let folder = folder("instant");
    let path = folder.join("notes.txt");
    let instant = SystemTime::now();
    let write = |text: &str| {
        fs::write(&path, text).unwrap();
        let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_modified(instant).unwrap();
    };
    write("mine");
    let (mut file, _) = TextFile::load(&path).unwrap();
    write("ours");
    assert_eq!(file.reload().unwrap().unwrap().text, "ours");
    assert_eq!(file.reload().unwrap(), None);
    write("them");
    let kept = file.save("last").unwrap().expect("a copy");
    assert_eq!(fs::read_to_string(&kept).unwrap(), "them");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn large_or_binary_files_are_read_only() {
    let folder = folder("limits");
    let path = folder.join("big");
    fs::write(&path, vec![b'a'; MAX_TEXT as usize]).unwrap();
    assert!(TextFile::load(&path).unwrap().1.editable);
    fs::write(&path, vec![b'a'; MAX_TEXT as usize + 1]).unwrap();
    let (_, loaded) = TextFile::load(&path).unwrap();
    assert_eq!(
        (loaded.text.len() as u64, loaded.editable),
        (MAX_TEXT, false)
    );
    fs::write(&path, [0xff, 0xfe, b'a']).unwrap();
    assert!(!TextFile::load(&path).unwrap().1.editable);
    assert!(TextFile::load(&folder).is_err());
    fs::remove_dir_all(&folder).unwrap();
}

#[cfg(unix)]
#[test]
fn saving_keeps_rights_and_links_and_leaves_nothing_behind() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    let folder = folder("rights");
    let path = folder.join("run.sh");
    fs::write(&path, "one").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o751)).unwrap();
    let link = folder.join("link.sh");
    symlink(&path, &link).unwrap();
    let (mut file, _) = TextFile::load(&link).unwrap();
    file.save("two").unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!(fs::read_to_string(&path).unwrap(), "two");
    assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o751);
    let twin = folder.join("twin.sh");
    fs::hard_link(&path, &twin).unwrap();
    file.save("three").unwrap();
    assert_eq!(fs::read_to_string(&twin).unwrap(), "three");
    assert_eq!(names(&folder), ["link.sh", "run.sh", "twin.sh"]);
    fs::remove_dir_all(&folder).unwrap();
}
