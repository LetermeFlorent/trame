use std::ops::Range;

use super::Found;
use crate::term::Screen;
use crate::term::grid::GridPoint;

#[derive(Default)]
pub struct Highlights {
    first_line: u64,
    spans: Vec<(Found, bool)>,
}

impl Highlights {
    pub fn of(screen: &Screen, rows: Range<isize>) -> Self {
        let first_line = screen.grid().first_visible_line();
        let line = |row: isize| first_line.saturating_add_signed(row as i64);
        Self {
            first_line,
            spans: screen.found_in(line(rows.start)..=line(rows.end)),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    pub fn at(&self, row: isize, col: usize) -> Option<bool> {
        let line = self.first_line.checked_add_signed(row as i64)?;
        let point = GridPoint::new(line, col);
        let after = self
            .spans
            .partition_point(|(found, _)| found.start <= point);
        let (found, current) = self.spans.get(after.checked_sub(1)?)?;
        (point <= found.end).then_some(*current)
    }
}
