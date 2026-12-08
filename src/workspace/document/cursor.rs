use super::Document;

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

impl Document {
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
}

pub(super) fn previous_boundary(line: &str, column: usize) -> usize {
    line[..column]
        .char_indices()
        .next_back()
        .map_or(0, |(index, _)| index)
}

pub(super) fn next_boundary(line: &str, column: usize) -> usize {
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
