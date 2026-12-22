use super::style::Style;
use crate::term::grid::Row;
use crate::term::{Cell, Color, Flags};

pub const MAX_TRANSCRIPT_BYTES: usize = 4 << 20;

const LINE_END: &[u8] = b"\r\n";
const RESET: &[u8] = b"\x1b[0m";
const CLEAR_REST: &[u8] = b"\x1b[K";

pub(super) fn encode(rows: &[Row], cols: usize, budget: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut starts = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        starts.push(out.len());
        let tinted = index > 0 && joins(&rows[index - 1], Some(row)) && starts_tinted(row);
        encode_row(row, cols, rows.get(index + 1), tinted, &mut out);
    }
    keep_tail(out, &starts, budget)
}

fn joins(row: &Row, next: Option<&Row>) -> bool {
    row.wrapped && next.is_some_and(|next| !next.is_blank())
}

pub(super) fn least_bytes(row: &Row, cols: usize, next: Option<&Row>) -> usize {
    let joined = joins(row, next);
    let cells = row.cells();
    let printed = drawn(row, joined).count();
    match joined {
        true => printed + cols.saturating_sub(cells.len()),
        false => printed + LINE_END.len(),
    }
}

fn drawn(row: &Row, joined: bool) -> impl Iterator<Item = (usize, &Cell)> {
    let cells = row.cells();
    let end = match joined {
        true => cells.len(),
        false => written_width(cells).max(row.marked_width()),
    };
    cells[..end]
        .iter()
        .enumerate()
        .filter(|(_, cell)| !cell.flags.contains(Flags::WIDE_SPACER))
}

fn starts_tinted(row: &Row) -> bool {
    row.cells()
        .first()
        .is_some_and(|cell| cell.bg != Color::Background)
}

fn encode_row(row: &Row, cols: usize, next: Option<&Row>, tinted: bool, out: &mut Vec<u8>) {
    let joined = joins(row, next);
    let cells = row.cells();
    let mut style = Style::PLAIN;
    let mut width = 0;
    for (col, cell) in drawn(row, joined) {
        width = col
            + if cell.flags.contains(Flags::WIDE) {
                2
            } else {
                1
            };
        let next = Style::of(cell);
        if next != style {
            next.write(out);
            style = next;
        }
        let mut buffer = [0; 4];
        let ch = if cell.flags.contains(Flags::IMAGE) {
            ' '
        } else {
            printable(cell.ch)
        };
        for ch in std::iter::once(ch).chain(row.marks(col).chars()) {
            out.extend_from_slice(ch.encode_utf8(&mut buffer).as_bytes());
        }
    }
    if style != Style::PLAIN {
        out.extend_from_slice(RESET);
    }
    if tinted && !joined && width < cols {
        out.extend_from_slice(CLEAR_REST);
    }
    match joined {
        true => out.resize(out.len() + cols.saturating_sub(cells.len()), b' '),
        false => out.extend_from_slice(LINE_END),
    }
}

fn written_width(cells: &[Cell]) -> usize {
    cells
        .iter()
        .rposition(|cell| !cell.is_blank())
        .map_or(0, |index| index + 1)
}

fn printable(ch: char) -> char {
    match ch {
        '\0'..=' ' | '\x7f' => ' ',
        _ => ch,
    }
}

fn keep_tail(mut out: Vec<u8>, starts: &[usize], budget: usize) -> Vec<u8> {
    if out.len() <= budget {
        return out;
    }
    let cut = starts
        .iter()
        .copied()
        .find(|start| out.len() - start <= budget)
        .unwrap_or(out.len());
    out.drain(..cut);
    out
}
