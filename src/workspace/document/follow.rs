use super::{Document, Loaded, Row, Spot, preview, split};
use crate::log_error;

impl Document {
    pub fn follow(&mut self) -> bool {
        if self.changed.is_some() || self.picture.is_some() || !self.file.may_have_changed() {
            return false;
        }
        match self.file.reload() {
            Ok(Some(loaded)) => {
                self.adopt(&loaded);
                true
            }
            Ok(None) => false,
            Err(error) => {
                log_error!("a changed file could not be read: {error}");
                false
            }
        }
    }

    fn adopt(&mut self, loaded: &Loaded) {
        let (lines, crlf) = split(&loaded.text);
        self.crlf = crlf;
        self.editable = loaded.editable;
        if self.preview.is_some() {
            self.preview = Some(preview(&loaded.text));
        }
        if !loaded.editable {
            self.history.clear();
            self.lines = lines;
            self.folds.clear();
            self.anchor = None;
            self.cursor = self.settled(self.cursor);
            return;
        }
        let most = self.lines.len().min(lines.len()) - 1;
        let pairs = self.lines.iter().zip(&lines);
        let head = pairs.take(most).take_while(|(a, b)| a == b).count();
        let ends = self.lines.iter().rev().zip(lines.iter().rev());
        let tail = ends.take(most - head).take_while(|(a, b)| a == b).count();
        let last = self.lines.len() - 1 - tail;
        let grown = lines.len() as isize - self.lines.len() as isize;
        let moved = |line: usize| match line > last {
            true => line.saturating_add_signed(grown),
            false => line,
        };
        let (cursor, anchor, top) = (self.cursor, self.anchor, self.top);
        let to = (last, self.lines[last].len());
        let text = lines[head..lines.len() - tail].join("\n");
        self.replace((head, 0), to, &text, false);
        let settled = |spot: Spot| self.settled((moved(spot.0), spot.1));
        let (cursor, anchor) = (settled(cursor), anchor.map(settled));
        self.cursor = cursor;
        self.anchor = anchor;
        if self.preview.is_none() {
            self.top = Row {
                line: moved(top.line),
                part: top.part,
            };
        }
    }
}
