use std::io::Write;

use super::style::Style;
use crate::term::cursor::SavedCursor;
use crate::term::cursor::charset::{Charset, CharsetState};
use crate::term::grid::Grid;
use crate::term::{Cell, CursorShape, Flags, Modes, REPLAYED_SIZE, Screen};

const SAVE_CURSOR: &[u8] = b"\x1b7";
const ENTER_SECOND: &[u8] = b"\x1b[?1047h";
const LEAVE_SECOND: &[u8] = b"\x1b[?1047l";
const ORIGIN: &[u8] = b"\x1b[?6h";
const NO_ORIGIN: &[u8] = b"\x1b[?6l";
const INSERT: &[u8] = b"\x1b[4h";
const NEW_LINE: &[u8] = b"\x1b[20h";
const LINE_DRAWING: [&[u8]; 2] = [b"\x1b(0", b"\x1b)0"];
const PLAIN_LETTERS: &[u8] = b"\x1b(B\x1b)B\x0f";
const SECOND_CHARSET: u8 = 0x0E;

pub(crate) fn size_mark(rows: usize, cols: usize) -> Vec<u8> {
    format!("\x1b[?{REPLAYED_SIZE};{rows};{cols}t").into_bytes()
}

pub(super) fn prelude(screen: &Screen, kept: usize, last_line: Option<u64>) -> Vec<u8> {
    let mut out = size_mark(screen.rows(), screen.cols());
    let grid = &screen.primary;
    if let Some(last) = last_line {
        let landed = kept.saturating_sub(1).min(screen.rows() - 1) as u64;
        let count = (landed + grid.screen_line(0)).saturating_sub(last);
        if count > 0 {
            write_place(&mut out, screen.rows() - 1, 0);
            out.resize(out.len() + count as usize, b'\n');
        }
    }
    let alternate = screen.alt_active();
    let [first, second] = screen.saved;
    write_saved(&mut out, grid, first);
    if alternate || second != SavedCursor::default() {
        out.extend_from_slice(ENTER_SECOND);
        write_saved(&mut out, &screen.alternate, second);
    }
    if !alternate && second != SavedCursor::default() {
        out.extend_from_slice(LEAVE_SECOND);
    }
    let (top, bottom) = (screen.scroll_top, screen.scroll_bottom);
    if (top, bottom) != (0, screen.rows() - 1) {
        let _ = write!(out, "\x1b[{};{}r", top + 1, bottom + 1);
    }
    let origin = screen.modes.contains(Modes::ORIGIN);
    if origin {
        out.extend_from_slice(ORIGIN);
    }
    let shown = if alternate { &screen.alternate } else { grid };
    let now = Spot {
        row: screen.cursor.row,
        col: screen.cursor.col,
        template: screen.cursor.template,
        pending: screen.cursor.pending_wrap,
        charsets: screen.charsets,
    };
    now.write(&mut out, shown, if origin { top } else { 0 });
    write_modes(&mut out, screen);
    out
}

struct Spot {
    row: usize,
    col: usize,
    template: Cell,
    pending: bool,
    charsets: CharsetState,
}

impl Spot {
    fn write(&self, out: &mut Vec<u8>, grid: &Grid, top: usize) {
        let row = self.row.saturating_sub(top);
        match self.pending {
            true => write_edge(out, grid, (self.row, row), self.col),
            false => write_place(out, row, self.col),
        }
        Style::of(&self.template).write(out);
        for (slot, code) in self.charsets.slots.iter().zip(LINE_DRAWING) {
            if *slot == Charset::LineDrawing {
                out.extend_from_slice(code);
            }
        }
        if self.charsets.active == 1 {
            out.push(SECOND_CHARSET);
        }
    }
}

fn write_saved(out: &mut Vec<u8>, grid: &Grid, saved: SavedCursor) {
    if saved.origin {
        out.extend_from_slice(ORIGIN);
    }
    let spot = Spot {
        row: saved.row,
        col: saved.col,
        template: saved.template,
        pending: saved.pending_wrap,
        charsets: saved.charsets,
    };
    spot.write(out, grid, 0);
    out.extend_from_slice(SAVE_CURSOR);
    out.extend_from_slice(PLAIN_LETTERS);
    if saved.origin {
        out.extend_from_slice(NO_ORIGIN);
    }
}

fn write_edge(out: &mut Vec<u8>, grid: &Grid, (row, shown): (usize, usize), col: usize) {
    let line = grid.row(row);
    let cell = |col: usize| line.cells().get(col).copied().unwrap_or_default();
    let wide = cell(col).flags.contains(Flags::WIDE_SPACER) && col > 0;
    let col = if wide { col - 1 } else { col };
    let cell = cell(col);
    write_place(out, shown, col);
    Style::of(&cell).write(out);
    let letter = if cell.ch.is_control() { ' ' } else { cell.ch };
    let text: String = std::iter::once(letter)
        .chain(line.marks(col).chars())
        .collect();
    out.extend_from_slice(text.as_bytes());
}

fn write_place(out: &mut Vec<u8>, row: usize, col: usize) {
    let _ = write!(out, "\x1b[{};{}H", row + 1, col + 1);
}

fn write_modes(out: &mut Vec<u8>, screen: &Screen) {
    for (mode, enabled) in screen.changed_modes() {
        let action = if enabled { 'h' } else { 'l' };
        let _ = write!(out, "\x1b[?{mode}{action}");
    }
    if screen.modes.contains(Modes::INSERT) {
        out.extend_from_slice(INSERT);
    }
    if screen.modes.contains(Modes::NEW_LINE) {
        out.extend_from_slice(NEW_LINE);
    }
    if screen.cursor_shape_set {
        let shape = match screen.cursor_shape {
            CursorShape::Block => 2,
            CursorShape::Underline => 4,
            CursorShape::Bar => 6,
        };
        let _ = write!(out, "\x1b[{shape} q");
    }
    if let Some(title) = screen.title() {
        let _ = write!(out, "\x1b]2;{title}\x1b\\");
    }
}
