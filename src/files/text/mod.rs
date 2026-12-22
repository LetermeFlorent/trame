mod disk;
#[cfg(test)]
mod tests;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};

use disk::{Stamp, keep_beside, read, write_over};

pub const MAX_TEXT: u64 = 4 * 1024 * 1024;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Loaded {
    pub text: String,
    pub editable: bool,
}

#[derive(Clone, Debug)]
pub struct TextFile {
    path: PathBuf,
    seen: Option<Stamp>,
    digest: u64,
}

impl TextFile {
    pub fn unread(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            seen: None,
            digest: 0,
        }
    }

    pub fn load(path: &Path) -> io::Result<(Self, Loaded)> {
        let mut file = Self::unread(path);
        let loaded = file.read()?;
        Ok((file, loaded))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn may_have_changed(&self) -> bool {
        Stamp::of(&self.path).is_some_and(|now| !now.proves_same(self.seen))
    }

    pub fn reload(&mut self) -> io::Result<Option<Loaded>> {
        if !self.may_have_changed() {
            return Ok(None);
        }
        let before = self.digest;
        let loaded = self.read()?;
        Ok((self.digest != before).then_some(loaded))
    }

    pub fn save(&mut self, text: &str) -> io::Result<Option<PathBuf>> {
        let bytes = text.as_bytes();
        let mut kept = None;
        if self.may_have_changed() {
            let (_, there) = read(&self.path, u64::MAX)?;
            let known = [self.digest, digest(bytes)].contains(&digest(&there));
            if !known {
                kept = Some(keep_beside(&self.path, &there)?);
            }
        }
        write_over(&self.path, bytes)?;
        self.seen = Stamp::of(&self.path);
        self.digest = digest(bytes);
        Ok(kept)
    }

    fn read(&mut self) -> io::Result<Loaded> {
        let (seen, bytes) = read(&self.path, MAX_TEXT + 1)?;
        self.seen = seen;
        self.digest = digest(&bytes);
        Ok(decoded(bytes))
    }
}

fn digest(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

fn decoded(mut bytes: Vec<u8>) -> Loaded {
    let whole = bytes.len() as u64 <= MAX_TEXT;
    bytes.truncate(MAX_TEXT as usize);
    match String::from_utf8(bytes) {
        Ok(text) => Loaded {
            text,
            editable: whole,
        },
        Err(error) => Loaded {
            text: String::from_utf8_lossy(error.as_bytes()).into_owned(),
            editable: false,
        },
    }
}
