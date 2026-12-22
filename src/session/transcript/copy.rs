use std::sync::Mutex;

use super::MAX_TRANSCRIPT_BYTES;
use super::encode::{encode, least_bytes};
use super::prelude::prelude;
use crate::session::lock;
use crate::term::Terminal;
use crate::term::grid::{Grid, Row};

pub struct TranscriptCopy {
    generation: u64,
    cols: usize,
    rows: Vec<Row>,
    prelude: Vec<u8>,
}

impl TranscriptCopy {
    pub fn take(terminal: &Mutex<Terminal>) -> Self {
        Self::of(&lock(terminal))
    }

    pub fn of(terminal: &Terminal) -> Self {
        let grid = &terminal.screen().primary;
        let last = last_written_line(grid);
        let rows = tail_rows(grid, last, MAX_TRANSCRIPT_BYTES);
        Self {
            generation: terminal.generation(),
            cols: grid.cols(),
            prelude: prelude(terminal.screen(), rows.len(), last),
            rows,
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn prelude(&self) -> &[u8] {
        &self.prelude
    }

    pub fn encode(&self, budget: usize) -> Vec<u8> {
        encode(&self.rows, self.cols, budget)
    }
}

fn tail_rows(grid: &Grid, last: Option<u64>, budget: usize) -> Vec<Row> {
    let Some(last) = last else {
        return Vec::new();
    };
    let mut used = 0;
    let mut next = None;
    let mut rows: Vec<Row> = (grid.first_line()..=last)
        .rev()
        .filter_map(|line| grid.line(line))
        .take_while(|row| {
            used += least_bytes(row, grid.cols(), next.replace(*row));
            used <= budget
        })
        .cloned()
        .collect();
    rows.reverse();
    rows
}

fn last_written_line(grid: &Grid) -> Option<u64> {
    (grid.first_line()..grid.end_line())
        .rev()
        .find(|line| grid.line(*line).is_some_and(|row| !row.is_blank()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_tail_that_fits_the_budget_is_copied() {
        let mut terminal = Terminal::new(4, 30, 1000);
        for line in 0..500 {
            terminal.feed(format!("\x1b[1mline {line}\x1b[0m\r\n").as_bytes());
        }
        terminal.feed("\u{4E2D}\u{6587}".repeat(20).as_bytes());
        let grid = &terminal.screen().primary;
        let last = last_written_line(grid);
        let every = tail_rows(grid, last, usize::MAX);
        for budget in [0, 1, 40, 41, 100, 1000, 3000] {
            let tail = tail_rows(grid, last, budget);
            assert!(tail.len() < every.len());
            assert_eq!(encode(&tail, 30, budget), encode(&every, 30, budget));
        }
    }
}
