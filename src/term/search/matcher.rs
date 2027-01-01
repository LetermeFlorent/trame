use std::collections::VecDeque;

use super::Found;
use crate::term::grid::GridPoint;

pub(super) struct Matcher<'a> {
    wanted: &'a [char],
    restarts: Vec<usize>,
    matched: usize,
    starts: VecDeque<GridPoint>,
}

impl<'a> Matcher<'a> {
    pub(super) fn new(wanted: &'a [char]) -> Self {
        Self {
            wanted,
            restarts: restarts(wanted),
            matched: 0,
            starts: VecDeque::with_capacity(wanted.len() + 1),
        }
    }

    pub(super) fn restart(&mut self) {
        self.matched = 0;
        self.starts.clear();
    }

    pub(super) fn hear(&mut self, ch: char, start: GridPoint, end: GridPoint) -> Option<Found> {
        self.starts.push_back(start);
        if self.starts.len() > self.wanted.len() {
            self.starts.pop_front();
        }
        self.matched = advance(self.wanted, &self.restarts, self.matched, ch);
        if self.matched < self.wanted.len() {
            return None;
        }
        self.matched = 0;
        let start = *self.starts.front()?;
        Some(Found { start, end })
    }
}

fn advance(wanted: &[char], restarts: &[usize], mut matched: usize, ch: char) -> usize {
    while matched > 0 && wanted[matched] != ch {
        matched = restarts[matched - 1];
    }
    matched + usize::from(wanted[matched] == ch)
}

fn restarts(wanted: &[char]) -> Vec<usize> {
    let mut table = Vec::with_capacity(wanted.len());
    let mut matched = 0;
    for (index, &ch) in wanted.iter().enumerate() {
        if index > 0 {
            matched = advance(wanted, &table, matched, ch);
        }
        table.push(matched);
    }
    table
}
