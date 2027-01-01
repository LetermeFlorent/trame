mod marks;
mod recycle;

use marks::MarkStore;

use crate::term::cell::{Cell, Flags};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    cells: Vec<Cell>,
    marks: MarkStore,
    pub wrapped: bool,
}

impl Row {
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    pub fn cell(&self, col: usize) -> Cell {
        self.cells.get(col).copied().unwrap_or_default()
    }

    pub fn cell_mut(&mut self, col: usize) -> &mut Cell {
        if col >= self.cells.len() {
            self.cells.resize(col + 1, Cell::default());
        }
        &mut self.cells[col]
    }

    pub(in crate::term) fn write_ascii(&mut self, col: usize, text: &[u8], template: &Cell) {
        self.clear_marks(col..col + text.len());
        if self.cells.len() < col {
            self.cells.resize(col, Cell::default());
        }
        let printed = |&byte: &u8| Cell {
            ch: byte.into(),
            ..*template
        };
        let (over, new) = text.split_at(text.len().min(self.cells.len() - col));
        for (cell, byte) in self.cells[col..].iter_mut().zip(over) {
            *cell = printed(byte);
        }
        self.cells.extend(new.iter().map(printed));
    }

    pub fn is_blank(&self) -> bool {
        self.marks.is_none() && self.cells.iter().all(Cell::is_blank)
    }

    pub fn clear_range(&mut self, start: usize, end: usize, template: &Cell) {
        self.clear_marks(start..end);
        let blank = Cell::blank_with(template);
        if blank == Cell::default() && end >= self.cells.len() {
            self.cells.truncate(start.min(self.cells.len()));
            self.trim();
            return;
        }
        if end > self.cells.len() {
            self.cells.resize(end, Cell::default());
        }
        for cell in &mut self.cells[start.min(end)..end] {
            *cell = blank;
        }
    }

    fn shiftable(&mut self, col: usize, count: usize, cols: usize) -> Option<usize> {
        if col >= cols {
            return None;
        }
        if self.cells.len() < cols {
            self.cells.resize(cols, Cell::default());
        }
        Some(count.min(cols - col))
    }

    pub fn insert_blanks(&mut self, col: usize, count: usize, cols: usize, template: &Cell) {
        let Some(count) = self.shiftable(col, count, cols) else {
            return;
        };
        self.cells[col..cols].rotate_right(count);
        self.rotate_marks(col..cols, count);
        self.clear_range(col, col + count, template);
    }

    pub fn delete_cells(&mut self, col: usize, count: usize, cols: usize, template: &Cell) {
        let Some(count) = self.shiftable(col, count, cols) else {
            return;
        };
        self.cells[col..cols].rotate_left(count);
        self.rotate_marks(col..cols, cols - col - count);
        self.clear_range(cols - count, cols, template);
    }

    pub fn truncate(&mut self, cols: usize) {
        self.cells.truncate(cols);
        self.clear_marks(cols..usize::MAX);
    }

    pub fn trim(&mut self) {
        if self.wrapped {
            return;
        }
        let kept = self.marked_width();
        while self.cells.len() > kept && self.cells.last() == Some(&Cell::default()) {
            self.cells.pop();
        }
    }

    pub fn compact(&mut self) {
        self.trim();
        self.cells.shrink_to_fit();
    }

    pub(crate) fn remap_links(&mut self, map: &[u16]) {
        for cell in &mut self.cells {
            cell.link = map.get(usize::from(cell.link)).copied().unwrap_or(0);
        }
    }

    pub fn text(&self) -> String {
        let mut text = printable(self, 0..self.len());
        let trimmed = text.trim_end().len();
        text.truncate(trimmed);
        text
    }
}

pub(in crate::term::grid) fn printable(row: &Row, cols: impl Iterator<Item = usize>) -> String {
    cols.map(|col| (col, row.cell(col)))
        .filter(|(_, cell)| !cell.flags.contains(Flags::WIDE_SPACER))
        .flat_map(|(col, cell)| {
            let ch = if cell.ch == '\0' || cell.flags.contains(Flags::IMAGE) {
                ' '
            } else {
                cell.ch
            };
            std::iter::once(ch).chain(row.marks(col).chars())
        })
        .collect()
}
