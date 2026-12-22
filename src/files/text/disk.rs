use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const KEPT: &str = "other-version";
const MOST_KEPT: usize = 1000;
const CLOCK_STEP: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stamp {
    modified: Option<SystemTime>,
    length: u64,
    settled: bool,
    #[cfg(unix)]
    inode: u64,
}

impl Stamp {
    pub(super) fn of(path: &Path) -> Option<Self> {
        fs::metadata(path).ok().map(|found| Self::from(&found))
    }

    pub(super) fn proves_same(self, seen: Option<Self>) -> bool {
        self.settled && seen == Some(self)
    }
}

fn is_settled(modified: SystemTime) -> bool {
    let gap = match modified.elapsed() {
        Ok(past) => past,
        Err(ahead) => ahead.duration(),
    };
    gap > CLOCK_STEP
}

impl From<&Metadata> for Stamp {
    fn from(found: &Metadata) -> Self {
        Self {
            modified: found.modified().ok(),
            length: found.len(),
            settled: found.modified().map_or(true, is_settled),
            #[cfg(unix)]
            inode: std::os::unix::fs::MetadataExt::ino(found),
        }
    }
}

pub(super) fn read(path: &Path, limit: u64) -> io::Result<(Option<Stamp>, Vec<u8>)> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a file"));
    }
    let file = File::open(path)?;
    let found = file.metadata()?;
    let mut bytes = Vec::new();
    file.take(limit).read_to_end(&mut bytes)?;
    Ok((Some(Stamp::from(&found)), bytes))
}

pub(super) fn keep_beside(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    for number in 1..=MOST_KEPT {
        let kept = beside(path, number);
        match OpenOptions::new().write(true).create_new(true).open(&kept) {
            Ok(mut file) => {
                file.write_all(bytes)?;
                return Ok(kept);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::from(io::ErrorKind::AlreadyExists))
}

fn beside(path: &Path, number: usize) -> PathBuf {
    let mut name = path.file_stem().unwrap_or_default().to_owned();
    name.push(format!(".{KEPT}-{number}"));
    if let Some(extension) = path.extension() {
        name.push(".");
        name.push(extension);
    }
    path.with_file_name(name)
}

pub(super) fn write_over(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let Some((mut fresh, temporary)) = stand_in(&path) else {
        return fs::write(&path, bytes);
    };
    fresh
        .write_all(bytes)
        .and_then(|()| fs::rename(&temporary, &path))
        .inspect_err(|_| {
            let _ = fs::remove_file(&temporary);
        })
}

#[cfg(unix)]
fn stand_in(path: &Path) -> Option<(File, PathBuf)> {
    use std::os::unix::fs::MetadataExt;

    let old = fs::metadata(path).ok().filter(|old| old.nlink() == 1)?;
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name()?);
    name.push(format!(".trame-{}", std::process::id()));
    let temporary = path.with_file_name(name);
    let fresh = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .ok()?;
    let same_owner = fresh
        .metadata()
        .is_ok_and(|new| (new.uid(), new.gid()) == (old.uid(), old.gid()));
    if same_owner && fresh.set_permissions(old.permissions()).is_ok() {
        return Some((fresh, temporary));
    }
    let _ = fs::remove_file(&temporary);
    None
}

#[cfg(not(unix))]
fn stand_in(_path: &Path) -> Option<(File, PathBuf)> {
    None
}
