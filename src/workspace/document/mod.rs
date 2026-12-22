mod cursor;
mod editing;
mod fold;
mod follow;
mod history;
mod markdown;
mod picture;
mod selection;
#[cfg(test)]
mod tests;
mod view;

use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::files::{Loaded, TextFile};
use crate::log_error;

pub use cursor::Move;
use fold::Folds;
pub use fold::Ruler;
use history::History;
pub use markdown::{LineKind, PreviewLine, is_markdown, preview};
pub use picture::{Picture, is_picture};
use view::Row;
pub use view::Shown;

pub const SAVE_PAUSE: Duration = Duration::from_millis(700);
const TAB: &str = "    ";

pub type Spot = (usize, usize);

#[derive(Debug)]
pub struct Document {
    file: TextFile,
    lines: Vec<String>,
    crlf: bool,
    cursor: Spot,
    anchor: Option<Spot>,
    goal: Option<f32>,
    editable: bool,
    markdown: bool,
    preview: Option<Vec<PreviewLine>>,
    top: Row,
    folds: Folds,
    shown: Vec<Shown>,
    history: History,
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
        let unread = || (TextFile::unread(path), Loaded::default());
        let (file, loaded) = match picture.is_some() {
            true => unread(),
            false => TextFile::load(path).unwrap_or_else(|error| {
                log_error!("a file could not open: {error}");
                unread()
            }),
        };
        let markdown = is_markdown(path);
        let preview = markdown.then(|| preview(&loaded.text));
        let (lines, crlf) = split(&loaded.text);
        Self {
            file,
            lines,
            crlf,
            cursor: (0, 0),
            anchor: None,
            goal: None,
            editable: loaded.editable,
            markdown,
            preview,
            top: Row::default(),
            folds: Folds::default(),
            shown: Vec::new(),
            history: History::default(),
            changed: None,
            picture,
        }
    }

    pub fn picture(&self) -> Option<&Picture> {
        self.picture.as_ref()
    }

    pub fn path(&self) -> &Path {
        self.file.path()
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn cursor(&self) -> Spot {
        self.cursor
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
        self.lines.join(if self.crlf { "\r\n" } else { "\n" })
    }

    pub fn toggle_preview(&mut self) {
        self.top = Row::default();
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
        let text = self.text();
        if let Some(kept) = self.file.save(&text)? {
            log_error!(
                "a file changed while it was edited, the other version is in {}",
                kept.display()
            );
        }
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

fn split(text: &str) -> (Vec<String>, bool) {
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    let ended = lines.len() - 1;
    let crlf = ended > 0 && lines[..ended].iter().all(|line| line.ends_with('\r'));
    if crlf {
        lines[..ended].iter_mut().for_each(|line| _ = line.pop());
    }
    (lines, crlf)
}

pub fn shown_text(line: &str) -> String {
    line.trim_end_matches('\r').replace('\t', TAB)
}
