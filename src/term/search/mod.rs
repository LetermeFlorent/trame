mod fold;
mod highlights;
mod matcher;

use std::ops::RangeInclusive;

use super::Screen;
use super::cell::{Cell, Flags};
use super::grid::{Grid, GridPoint};
use fold::{folded, letters};
pub use highlights::Highlights;
use matcher::Matcher;

const TOP_MARGIN: u64 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    pub start: GridPoint,
    pub end: GridPoint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tally {
    pub rank: usize,
    pub total: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Older,
    Newer,
}

#[derive(Clone, Debug)]
pub(crate) struct Search {
    text: String,
    wanted: Vec<char>,
    found: Vec<Found>,
    anchor: GridPoint,
    settled: u64,
    shape: Option<(usize, bool)>,
}

impl Search {
    fn new(text: &str, anchor: GridPoint) -> Self {
        let mut wanted = letters(text);
        if wanted.iter().all(|ch| *ch == ' ') {
            wanted.clear();
        }
        Self {
            text: text.to_owned(),
            wanted,
            found: Vec::new(),
            anchor,
            settled: 0,
            shape: None,
        }
    }

    fn refresh(&mut self, grid: &Grid, alternate: bool) {
        if self.wanted.is_empty() {
            return;
        }
        let shape = Some((grid.cols(), alternate));
        if self.shape != shape {
            self.shape = shape;
            self.settled = 0;
        }
        let screen = grid.screen_line(0);
        let from = paragraph_start(grid, self.settled.min(screen).max(grid.first_line()));
        let kept = self.before(from);
        self.found.truncate(kept);
        let gone = self.before(grid.first_line());
        self.found.drain(..gone);
        self.scan(grid, from);
        self.settled = screen;
    }

    fn before(&self, line: u64) -> usize {
        self.found.partition_point(|found| found.start.line < line)
    }

    fn scan(&mut self, grid: &Grid, from: u64) {
        let mut matcher = Matcher::new(&self.wanted);
        for line in from..grid.end_line() {
            let Some(row) = grid.line(line) else {
                continue;
            };
            for (col, cell) in row.cells().iter().take(grid.cols()).enumerate() {
                if cell.flags.contains(Flags::WIDE_SPACER) {
                    continue;
                }
                let start = GridPoint::new(line, col);
                let end = GridPoint::new(line, col + usize::from(cell.columns()) - 1);
                self.found.extend(matcher.hear(letter(cell), start, end));
            }
            if !row.wrapped {
                matcher.restart();
            }
        }
    }

    fn current(&self) -> Option<usize> {
        let after = self
            .found
            .partition_point(|found| found.start <= self.anchor);
        (!self.found.is_empty()).then(|| after.saturating_sub(1))
    }

    fn step(&mut self, step: Step) {
        let (Some(current), total) = (self.current(), self.found.len()) else {
            return;
        };
        let next = match step {
            Step::Older => (current + total - 1) % total,
            Step::Newer => (current + 1) % total,
        };
        self.anchor = self.found[next].start;
    }
}

fn paragraph_start(grid: &Grid, line: u64) -> u64 {
    let joined = |line: &u64| grid.line(*line).is_some_and(|row| row.wrapped);
    let above = (grid.first_line()..line).rev().take_while(joined).last();
    above.unwrap_or(line)
}

fn letter(cell: &Cell) -> char {
    match cell.ch {
        '\0' => ' ',
        _ if cell.flags.contains(Flags::IMAGE) || cell.flags.contains(Flags::HIDDEN) => ' ',
        ch => folded(ch),
    }
}

impl Screen {
    pub fn search(&mut self, text: &str) {
        let last = self.search.take();
        if last.as_ref().is_some_and(|search| search.text == text) {
            self.search = last;
            return self.refresh_search();
        }
        let grid = self.grid();
        let bottom = grid.first_visible_line() + grid.rows() as u64;
        let anchor = last.map_or(GridPoint::new(bottom, 0), |search| search.anchor);
        self.search = Some(Search::new(text, anchor));
        self.refresh_search();
        self.reveal_found();
    }

    pub fn stop_search(&mut self) {
        self.search = None;
    }

    pub fn step_search(&mut self, step: Step) {
        self.refresh_search();
        if let Some(search) = &mut self.search {
            search.step(step);
        }
        self.reveal_found();
    }

    pub fn search_tally(&self) -> Option<Tally> {
        let search = self.search.as_ref()?;
        let total = search.found.len();
        Some(Tally {
            rank: search.current().map_or(0, |current| total - current),
            total,
        })
    }

    pub fn found_in(&self, lines: RangeInclusive<u64>) -> Vec<(Found, bool)> {
        let Some(search) = &self.search else {
            return Vec::new();
        };
        let current = search.current();
        let skipped = search
            .found
            .partition_point(|found| found.end.line < *lines.start());
        let rest = search.found.iter().enumerate().skip(skipped);
        rest.take_while(|(_, found)| found.start.line <= *lines.end())
            .map(|(index, found)| (*found, Some(index) == current))
            .collect()
    }

    fn refresh_search(&mut self) {
        let Some(mut search) = self.search.take() else {
            return;
        };
        search.refresh(self.grid(), self.alt_active());
        self.search = Some(search);
    }

    fn reveal_found(&mut self) {
        let Some(search) = &self.search else {
            return;
        };
        let Some(current) = search.current() else {
            return;
        };
        let line = search.found[current].start.line;
        let grid = self.grid();
        let first = grid.first_visible_line();
        let rows = grid.rows() as u64;
        let margin = TOP_MARGIN.min(rows / 2);
        if !(first + margin..first + rows).contains(&line) {
            let target = line.saturating_sub(rows / 2);
            self.scroll_display(first as isize - target as isize);
        }
    }
}
