mod cursor;
mod editing;
mod file;
mod markdown;
mod picture;
#[cfg(test)]
mod tests;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::log_error;

pub use cursor::Move;
#[cfg(test)]
use file::MAX_BYTES;
pub use markdown::{LineKind, PreviewLine, is_markdown, preview};
pub use picture::{Picture, is_picture};

pub const SAVE_PAUSE: Duration = Duration::from_millis(700);
const TAB: &str = "    ";

#[derive(Debug)]
pub struct Document {
    path: PathBuf,
    lines: Vec<String>,
    line: usize,
    column: usize,
    editable: bool,
    markdown: bool,
    preview: Option<Vec<PreviewLine>>,
    first: usize,
    changed: Option<Instant>,
    picture: Option<Picture>,
}

impl Document {
    pub fn open(path: &Path) -> Self {
        let picture = is_picture(path)
            .then(|| picture::load(path))
            .and_then(|loaded| {
                loaded
                    .map_err(|error| log_error!("a picture could not open: {error}"))
                    .ok()
            });
        let read = match picture.is_some() {
            true => Ok(file::Loaded {
                text: String::new(),
                editable: false,
            }),
            false => file::load(path),
        };
        let loaded = read.unwrap_or_else(|error| {
            log_error!("a file could not open: {error}");
            file::Loaded {
                text: String::new(),
                editable: false,
            }
        });
        let markdown = is_markdown(path);
        let preview = markdown.then(|| preview(&loaded.text));
        Self {
            path: path.to_path_buf(),
            lines: loaded.text.split('\n').map(str::to_owned).collect(),
            line: 0,
            column: 0,
            editable: loaded.editable,
            markdown,
            preview,
            first: 0,
            changed: None,
            picture,
        }
    }

    pub fn picture(&self) -> Option<&Picture> {
        self.picture.as_ref()
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn cursor(&self) -> (usize, usize) {
        (self.line, self.column)
    }

    pub fn first(&self) -> usize {
        self.first
    }

    pub fn is_editable(&self) -> bool {
        self.editable
    }

    pub fn is_markdown(&self) -> bool {
        self.markdown
    }

    pub fn preview(&self) -> Option<&[PreviewLine]> {
        self.preview.as_deref()
    }

    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    pub fn toggle_preview(&mut self) {
        self.first = 0;
        self.preview = match self.preview.take() {
            Some(_) => None,
            None if self.markdown => Some(preview(&self.text())),
            None => None,
        };
    }

    pub fn takes_input(&self) -> bool {
        self.editable && self.preview.is_none()
    }

    pub fn save_at(&self) -> Option<Instant> {
        self.changed.map(|at| at + SAVE_PAUSE)
    }

    pub fn save(&mut self) -> io::Result<()> {
        if self.changed.is_none() {
            return Ok(());
        }
        fs::write(&self.path, self.text())?;
        self.changed = None;
        Ok(())
    }

    pub fn save_logged(&mut self) {
        if let Err(error) = self.save() {
            self.changed = Some(Instant::now());
            log_error!("a file could not be saved: {error}");
        }
    }
}

impl Drop for Document {
    fn drop(&mut self) {
        self.save_logged();
    }
}

pub fn shown_text(line: &str) -> String {
    line.trim_end_matches('\r').replace('\t', TAB)
}
