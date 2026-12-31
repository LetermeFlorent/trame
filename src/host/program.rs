use std::env;
use std::io;
use std::path::PathBuf;
use std::sync::OnceLock;

static PLACE: Place = Place::new();

pub fn place() -> io::Result<PathBuf> {
    PLACE.first(env::current_exe)
}

#[derive(Default)]
pub struct Place(OnceLock<PathBuf>);

impl Place {
    pub const fn new() -> Self {
        Self(OnceLock::new())
    }

    pub fn first(&self, read: impl FnOnce() -> io::Result<PathBuf>) -> io::Result<PathBuf> {
        if let Some(place) = self.0.get() {
            return Ok(place.clone());
        }
        let place = read()?;
        Ok(self.0.get_or_init(|| place).clone())
    }
}
