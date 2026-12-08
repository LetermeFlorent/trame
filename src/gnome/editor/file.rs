use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

pub const MAX_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Loaded {
    pub text: String,
    pub editable: bool,
}

pub fn load(path: &Path) -> io::Result<Loaded> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    let whole = bytes.len() as u64 <= MAX_BYTES;
    bytes.truncate(MAX_BYTES as usize);
    Ok(match String::from_utf8(bytes) {
        Ok(text) => Loaded {
            text,
            editable: whole,
        },
        Err(error) => Loaded {
            text: String::from_utf8_lossy(error.as_bytes()).into_owned(),
            editable: false,
        },
    })
}
