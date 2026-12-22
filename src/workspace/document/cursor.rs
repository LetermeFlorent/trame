use super::view::Row;
use super::{Document, Ruler, Spot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    WordLeft,
    WordRight,
    Top,
    Bottom,
}

#[derive(PartialEq, Eq)]
enum Class {
    Blank,
    Word,
    Sign,
}

impl Document {
    pub fn go(&mut self, step: Move, ruler: &mut Ruler) {
        let edges = self.selection();
        self.anchor = None;
        self.cursor = match (step, edges) {
            (Move::Left, Some((start, _))) => start,
            (Move::Right, Some((_, end))) => end,
            _ => return self.step(step, ruler),
        };
        self.goal = None;
    }

    pub fn extend(&mut self, step: Move, ruler: &mut Ruler) {
        self.anchor.get_or_insert(self.cursor);
        self.step(step, ruler);
    }

    fn step(&mut self, step: Move, ruler: &mut Ruler) {
        let rows = ruler.rows.max(1) as isize;
        let (line, column) = self.cursor;
        self.cursor = match step {
            Move::Up => return self.go_rows(-1, ruler),
            Move::Down => return self.go_rows(1, ruler),
            Move::PageUp => return self.go_rows(-rows, ruler),
            Move::PageDown => return self.go_rows(rows, ruler),
            Move::Left => self.before(self.cursor),
            Move::Right => self.after(self.cursor),
            Move::WordLeft => self.word_before(self.cursor),
            Move::WordRight => self.word_after(self.cursor),
            Move::Top => (0, 0),
            Move::Bottom => self.end(),
            Move::Home | Move::End => {
                let row = self.row_of((line, column), ruler);
                let shown = self.shown_row(row, ruler);
                match step {
                    Move::Home => (line, shown.start),
                    _ if shown.last => (line, shown.end),
                    _ => (line, previous_boundary(&self.lines[line], shown.end)),
                }
            }
        };
        self.goal = None;
    }

    fn go_rows(&mut self, delta: isize, ruler: &mut Ruler) {
        let (line, column) = self.cursor;
        let from = self.row_of(self.cursor, ruler);
        let start = self.shown_row(from, ruler).start;
        let goal = match self.goal {
            Some(goal) => goal,
            None => ruler.width(&self.lines[line][start..column]),
        };
        let to = self.walk(from, delta, ruler);
        self.cursor = self.spot_in(to, goal, ruler);
        self.goal = Some(goal);
    }

    fn spot_in(&mut self, row: Row, x: f32, ruler: &mut Ruler) -> Spot {
        let shown = self.shown_row(row, ruler);
        let line = &self.lines[row.line];
        let column = shown.start + ruler.nearest(&line[shown.start..shown.end], x);
        match column == shown.end && !shown.last {
            true => (row.line, previous_boundary(line, column)),
            false => (row.line, column),
        }
    }

    pub(super) fn end(&self) -> Spot {
        let line = self.lines.len() - 1;
        (line, self.lines[line].len())
    }

    pub(super) fn before(&self, (line, column): Spot) -> Spot {
        match column {
            0 if line == 0 => (0, 0),
            0 => (line - 1, self.lines[line - 1].len()),
            _ => (line, previous_boundary(&self.lines[line], column)),
        }
    }

    pub(super) fn after(&self, (line, column): Spot) -> Spot {
        let text = &self.lines[line];
        match text[column..].chars().next() {
            Some(c) => (line, column + c.len_utf8()),
            None if line + 1 < self.lines.len() => (line + 1, 0),
            None => (line, column),
        }
    }

    pub(super) fn word_before(&self, (line, column): Spot) -> Spot {
        let text = &self.lines[line][..column];
        let solid = text.trim_end();
        let Some(last) = solid.chars().next_back() else {
            return match column {
                0 => self.before((line, column)),
                _ => (line, 0),
            };
        };
        let class = class(last);
        let kept = solid.trim_end_matches(|c| self::class(c) == class);
        (line, kept.len())
    }

    pub(super) fn word_after(&self, (line, column): Spot) -> Spot {
        let text = &self.lines[line][column..];
        let Some(first) = text.chars().next() else {
            return self.after((line, column));
        };
        let class = class(first);
        let rest = text.trim_start_matches(|c| self::class(c) == class);
        (line, self.lines[line].len() - rest.trim_start().len())
    }

    pub(super) fn word_at(&self, (line, column): Spot) -> (Spot, Spot) {
        let text = &self.lines[line];
        let (left, right) = text.split_at(column);
        let Some(under) = right.chars().next().or_else(|| left.chars().next_back()) else {
            return ((line, 0), (line, 0));
        };
        let same = |c| class(c) == class(under);
        let start = left.trim_end_matches(same).len();
        let end = text.len() - right.trim_start_matches(same).len();
        ((line, start), (line, end))
    }

    pub(super) fn settled(&self, (line, column): Spot) -> Spot {
        let line = line.min(self.lines.len() - 1);
        (line, floor_boundary(&self.lines[line], column))
    }
}

fn class(c: char) -> Class {
    match c {
        c if c.is_whitespace() => Class::Blank,
        c if c.is_alphanumeric() || c == '_' => Class::Word,
        _ => Class::Sign,
    }
}

fn previous_boundary(line: &str, column: usize) -> usize {
    line[..column]
        .char_indices()
        .next_back()
        .map_or(0, |(index, _)| index)
}

fn floor_boundary(line: &str, column: usize) -> usize {
    let mut column = column.min(line.len());
    while !line.is_char_boundary(column) {
        column -= 1;
    }
    column
}
