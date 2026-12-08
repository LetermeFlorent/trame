mod file;
mod markdown;
#[cfg(test)]
mod tests;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::log_error;

#[cfg(test)]
use file::MAX_BYTES;
pub use markdown::{LineKind, PreviewLine, is_markdown, preview};

pub const SAVE_PAUSE: Duration = Duration::from_millis(700);
const TAB: &str = "    ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp(usize),
    PageDown(usize),
}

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
}

impl Document {
    pub fn open(path: &Path) -> Self {
        let loaded = file::load(path).unwrap_or_else(|error| {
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
        }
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

    pub fn insert(&mut self, text: &str) -> bool {
        if !self.takes_input() || text.is_empty() {
            return false;
        }
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let rest = self.lines[self.line].split_off(self.column);
        let mut parts = text.split('\n');
        if let Some(head) = parts.next() {
            self.lines[self.line].push_str(head);
        }
        for part in parts {
            self.line += 1;
            self.lines.insert(self.line, part.to_owned());
        }
        self.column = self.lines[self.line].len();
        self.lines[self.line].push_str(&rest);
        self.touch()
    }

    pub fn erase_back(&mut self) -> bool {
        if !self.takes_input() || (self.line == 0 && self.column == 0) {
            return false;
        }
        match self.column {
            0 => {
                let joined = self.lines.remove(self.line);
                self.line -= 1;
                self.column = self.lines[self.line].len();
                self.lines[self.line].push_str(&joined);
            }
            _ => {
                let start = previous_boundary(&self.lines[self.line], self.column);
                self.lines[self.line].replace_range(start..self.column, "");
                self.column = start;
            }
        }
        self.touch()
    }

    pub fn erase_forward(&mut self) -> bool {
        if !self.takes_input() {
            return false;
        }
        let current = &self.lines[self.line];
        if self.column < current.len() {
            let end = next_boundary(current, self.column);
            self.lines[self.line].replace_range(self.column..end, "");
            return self.touch();
        }
        if self.line + 1 >= self.lines.len() {
            return false;
        }
        let joined = self.lines.remove(self.line + 1);
        self.lines[self.line].push_str(&joined);
        self.touch()
    }

    pub fn go(&mut self, step: Move) {
        let line = &self.lines[self.line];
        match step {
            Move::Left if self.column > 0 => self.column = previous_boundary(line, self.column),
            Move::Left if self.line > 0 => {
                self.line -= 1;
                self.column = self.lines[self.line].len();
            }
            Move::Right if self.column < line.len() => {
                self.column = next_boundary(line, self.column)
            }
            Move::Right if self.line + 1 < self.lines.len() => {
                self.line += 1;
                self.column = 0;
            }
            Move::Left | Move::Right => {}
            Move::Home => self.column = 0,
            Move::End => self.column = line.len(),
            Move::Up => self.go_to_line(self.line.saturating_sub(1)),
            Move::Down => self.go_to_line(self.line + 1),
            Move::PageUp(rows) => self.go_to_line(self.line.saturating_sub(rows)),
            Move::PageDown(rows) => self.go_to_line(self.line + rows),
        }
    }

    pub fn place(&mut self, line: usize, column: usize) {
        self.line = line.min(self.lines.len() - 1);
        self.column = floor_boundary(&self.lines[self.line], column);
    }

    fn go_to_line(&mut self, line: usize) {
        let chars = self.lines[self.line][..self.column].chars().count();
        self.line = line.min(self.lines.len() - 1);
        let target = &self.lines[self.line];
        self.column = target
            .char_indices()
            .nth(chars)
            .map_or(target.len(), |(index, _)| index);
    }

    pub fn shown_lines(&self) -> usize {
        self.preview.as_ref().map_or(self.lines.len(), Vec::len)
    }

    pub fn scroll_by(&mut self, delta: isize, rows: usize) {
        let last = self.shown_lines().saturating_sub(rows.max(1));
        self.first = self.first.saturating_add_signed(delta).min(last);
    }

    pub fn reveal(&mut self, rows: usize) {
        let rows = rows.max(1);
        if self.line < self.first {
            self.first = self.line;
        } else if self.line >= self.first + rows {
            self.first = self.line + 1 - rows;
        }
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

    fn touch(&mut self) -> bool {
        self.changed = Some(Instant::now());
        true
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

fn previous_boundary(line: &str, column: usize) -> usize {
    line[..column]
        .char_indices()
        .next_back()
        .map_or(0, |(index, _)| index)
}

fn next_boundary(line: &str, column: usize) -> usize {
    line[column..]
        .chars()
        .next()
        .map_or(line.len(), |c| column + c.len_utf8())
}

fn floor_boundary(line: &str, column: usize) -> usize {
    let mut column = column.min(line.len());
    while !line.is_char_boundary(column) {
        column -= 1;
    }
    column
}
