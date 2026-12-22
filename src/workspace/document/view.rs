use std::rc::Rc;

use super::{Document, Ruler, Spot};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Row {
    pub line: usize,
    pub part: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub line: usize,
    pub start: usize,
    pub end: usize,
    pub last: bool,
}

impl Shown {
    pub fn holds(&self, (line, column): Spot) -> bool {
        let inside = self.start <= column && (column < self.end || self.last);
        self.line == line && inside
    }
}

impl Document {
    pub fn shown(&self) -> &[Shown] {
        &self.shown
    }

    pub fn first(&self) -> usize {
        self.top.line
    }

    pub fn refold(&mut self) {
        self.folds.clear();
    }

    pub fn arrange(&mut self, ruler: &mut Ruler) {
        self.shown.clear();
        if self.preview.is_some() || self.picture.is_some() {
            return;
        }
        self.settle_top(ruler);
        let mut row = self.top;
        while self.shown.len() <= ruler.rows {
            let shown = self.shown_row(row, ruler);
            self.shown.push(shown);
            let next = self.walk(row, 1, ruler);
            if next == row {
                break;
            }
            row = next;
        }
    }

    pub fn scroll_by(&mut self, delta: isize, ruler: &mut Ruler) {
        if let Some(preview) = &self.preview {
            let last = preview.len().saturating_sub(1);
            self.top.line = self.top.line.saturating_add_signed(delta).min(last);
            return;
        }
        self.settle_top(ruler);
        let end = self.last_row(ruler);
        let last = self.walk(end, -reach(ruler), ruler);
        self.top = self.walk(self.top, delta, ruler).min(last);
    }

    pub fn reveal(&mut self, ruler: &mut Ruler) {
        if self.preview.is_some() {
            return;
        }
        self.settle_top(ruler);
        let caret = self.row_of(self.cursor, ruler);
        let highest = self.walk(caret, -reach(ruler), ruler);
        self.top = self.top.clamp(highest, caret);
    }

    pub(super) fn starts(&mut self, line: usize, ruler: &mut Ruler) -> Rc<[usize]> {
        self.folds.starts(line, &self.lines[line], ruler)
    }

    pub(super) fn row_of(&mut self, (line, column): Spot, ruler: &mut Ruler) -> Row {
        let starts = self.starts(line, ruler);
        let part = starts.partition_point(|start| *start <= column) - 1;
        Row { line, part }
    }

    pub(super) fn shown_row(&mut self, row: Row, ruler: &mut Ruler) -> Shown {
        let starts = self.starts(row.line, ruler);
        let next = starts.get(row.part + 1).copied();
        Shown {
            line: row.line,
            start: starts[row.part],
            end: next.unwrap_or(self.lines[row.line].len()),
            last: next.is_none(),
        }
    }

    pub(super) fn walk(&mut self, from: Row, delta: isize, ruler: &mut Ruler) -> Row {
        let mut row = from;
        let mut left = delta.unsigned_abs();
        while left > 0 {
            let parts = self.starts(row.line, ruler).len();
            let room = match delta > 0 {
                true => parts - 1 - row.part,
                false => row.part,
            };
            let step = room.min(left);
            left -= step;
            row.part = match delta > 0 {
                true => row.part + step,
                false => row.part - step,
            };
            if left == 0 {
                break;
            }
            if delta > 0 && row.line + 1 < self.lines.len() {
                row = Row {
                    line: row.line + 1,
                    part: 0,
                };
            } else if delta < 0 && row.line > 0 {
                let line = row.line - 1;
                let part = self.starts(line, ruler).len() - 1;
                row = Row { line, part };
            } else {
                break;
            }
            left -= 1;
        }
        row
    }

    fn last_row(&mut self, ruler: &mut Ruler) -> Row {
        let line = self.lines.len() - 1;
        let part = self.starts(line, ruler).len() - 1;
        Row { line, part }
    }

    fn settle_top(&mut self, ruler: &mut Ruler) {
        let line = self.top.line.min(self.lines.len() - 1);
        let part = self.top.part.min(self.starts(line, ruler).len() - 1);
        self.top = Row { line, part };
    }
}

fn reach(ruler: &Ruler) -> isize {
    ruler.rows.max(1) as isize - 1
}
