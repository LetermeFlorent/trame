use std::time::Instant;

use super::history::{Change, end_of};
use super::{Document, Move, Spot};

impl Document {
    pub fn insert(&mut self, text: &str) -> bool {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let (from, to) = self.selection().unwrap_or((self.cursor, self.cursor));
        !text.is_empty() && self.edit(from, to, &text, true)
    }

    pub fn cut(&mut self) -> bool {
        self.selection()
            .is_some_and(|(from, to)| self.edit(from, to, "", false))
    }

    pub fn erase(&mut self, step: Move) -> bool {
        let here = self.cursor;
        let (from, to) = self.selection().unwrap_or(match step {
            Move::Left => (self.before(here), here),
            Move::WordLeft => (self.word_before(here), here),
            Move::Right => (here, self.after(here)),
            Move::WordRight => (here, self.word_after(here)),
            _ => (here, here),
        });
        from != to && self.edit(from, to, "", false)
    }

    pub fn undo(&mut self) -> bool {
        if !self.takes_input() {
            return false;
        }
        let Some(change) = self.history.undo() else {
            return false;
        };
        let to = end_of(change.at, &change.added);
        self.swap(change.at, to, &change.removed);
        self.touch()
    }

    pub fn redo(&mut self) -> bool {
        if !self.takes_input() {
            return false;
        }
        let Some(change) = self.history.redo() else {
            return false;
        };
        let to = end_of(change.at, &change.removed);
        self.swap(change.at, to, &change.added);
        self.touch()
    }

    fn edit(&mut self, from: Spot, to: Spot, text: &str, typed: bool) -> bool {
        if !self.takes_input() {
            return false;
        }
        self.replace(from, to, text, typed);
        self.touch()
    }

    pub(super) fn replace(&mut self, from: Spot, to: Spot, text: &str, typed: bool) {
        let removed = self.between(from, to);
        self.swap(from, to, text);
        self.history.record(Change {
            at: from,
            removed,
            added: text.to_owned(),
            typed,
        });
    }

    fn swap(&mut self, from: Spot, to: Spot, text: &str) {
        let tail = self.lines[to.0][to.1..].to_owned();
        self.lines[from.0].truncate(from.1);
        let mut parts = text.split('\n');
        self.lines[from.0].push_str(parts.next().unwrap_or_default());
        self.lines
            .splice(from.0 + 1..to.0 + 1, parts.map(str::to_owned));
        self.cursor = end_of(from, text);
        self.lines[self.cursor.0].push_str(&tail);
        self.anchor = None;
        self.goal = None;
        match self.cursor.0 == to.0 {
            true if from.0 == to.0 => self.folds.forget(from.0),
            _ => self.folds.clear(),
        }
    }

    fn touch(&mut self) -> bool {
        self.changed = Some(Instant::now());
        true
    }
}
