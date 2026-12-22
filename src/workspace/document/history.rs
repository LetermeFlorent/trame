use std::collections::VecDeque;

use super::Spot;

const MOST_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug)]
pub(super) struct Change {
    pub at: Spot,
    pub removed: String,
    pub added: String,
    pub typed: bool,
}

#[derive(Debug, Default)]
pub(super) struct History {
    done: VecDeque<Change>,
    undone: Vec<Change>,
    bytes: usize,
}

impl Change {
    fn weight(&self) -> usize {
        size_of::<Self>() + self.removed.len() + self.added.len()
    }

    fn continues(&self, last: &Self) -> bool {
        let new_word = |text: &str| text.ends_with(char::is_whitespace);
        self.typed
            && last.typed
            && self.removed.is_empty()
            && !self.added.contains('\n')
            && self.at == end_of(last.at, &last.added)
            && (new_word(&last.added) || !new_word(&self.added))
    }
}

impl History {
    pub(super) fn record(&mut self, change: Change) {
        self.undone.clear();
        match self.done.back_mut() {
            Some(last) if change.continues(last) => {
                last.added.push_str(&change.added);
                self.bytes += change.added.len();
            }
            _ => self.push(change),
        }
        while self.bytes > MOST_BYTES && self.done.len() > 1 {
            let oldest = self.done.pop_front();
            self.bytes -= oldest.map_or(0, |change| change.weight());
        }
    }

    pub(super) fn undo(&mut self) -> Option<Change> {
        let change = self.done.pop_back()?;
        self.bytes -= change.weight();
        self.undone.push(change.clone());
        Some(change)
    }

    pub(super) fn redo(&mut self) -> Option<Change> {
        let change = self.undone.pop()?;
        self.push(change.clone());
        Some(change)
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    fn push(&mut self, change: Change) {
        self.bytes += change.weight();
        self.done.push_back(change);
    }
}

pub(super) fn end_of(at: Spot, text: &str) -> Spot {
    match text.rsplit_once('\n') {
        Some((before, last)) => (at.0 + before.matches('\n').count() + 1, last.len()),
        None => (at.0, at.1 + text.len()),
    }
}
