mod curl;
mod glyphs;
pub(super) mod style;

use gtk::graphene;
use gtk::prelude::*;
use trame::geometry::Rect;
use trame::term::grid::Row;
use trame::term::{Cell, Flags, Screen};
use trame::theme::Rgba;
use trame::ui::terminal::boxes::{draw, is_drawn};
use trame::ui::terminal::links::LinkSpan;
use trame::ui::terminal::{CursorPlace, Ink};

use super::Paint;
use super::boxes::{SnapshotPen, light_width};
use super::strips::RowCells;
use glyphs::draw_text;
use style::{Over, Style, decorate, style};

const NUL_CHAR: char = '\0';

struct Run {
    col: usize,
    columns: usize,
    text: String,
    style: Style,
    alone: bool,
}

pub fn draw_row(paint: &Paint, screen: &Screen, item: &RowCells, block: Option<CursorPlace>) {
    let line = screen.grid().view_row(item.row);
    let links = row_links(paint, item.row);
    let mut run: Option<Run> = None;
    for (col, cell) in item.cells.iter().enumerate() {
        if cell.flags.contains(Flags::WIDE_SPACER) {
            continue;
        }
        if cell.flags.contains(Flags::IMAGE) {
            flush(paint, item.y, run.take());
            continue;
        }
        let linked = links.iter().any(|span| span.covers(col));
        let over = over_cell(paint, screen, (item.row, col), block);
        let next_style = style(paint, cell, over, linked);
        let columns = usize::from(cell.columns());
        if is_drawn(cell.ch) && !cell.flags.contains(Flags::HIDDEN) {
            flush(paint, item.y, run.take());
            let area = paint.cell_y(item.y, col, columns);
            if draw_box(paint, area, cell.ch, next_style.color) {
                decorate(paint, area, next_style);
                continue;
            }
        }
        let text = cell_text(cell, line, col, columns);
        let next = Run {
            col,
            columns,
            alone: !text.is_ascii() || cell.flags.contains(Flags::WIDE),
            text,
            style: next_style,
        };
        place(paint, item.y, &mut run, next);
    }
    flush(paint, item.y, run);
}

fn over_cell(
    paint: &Paint,
    screen: &Screen,
    at: (isize, usize),
    block: Option<CursorPlace>,
) -> Over {
    let (row, col) = at;
    let under =
        usize::try_from(row).is_ok_and(|row| block.is_some_and(|place| place.covers(row, col)));
    if under {
        Over::Cursor
    } else if screen.grid().is_selected_in_view(row, col) {
        Over::Selection
    } else if paint.found.at(row, col) == Some(true) {
        Over::Found
    } else {
        Over::Nothing
    }
}

fn draw_box(paint: &Paint, area: graphene::Rect, ch: char, color: Rgba) -> bool {
    let width = paint
        .box_light
        .get_or_init(|| light_width(&paint.view.pango_context(), &paint.metrics.font));
    let rect = Rect::new(area.x(), area.y(), area.width(), area.height());
    let ink = Ink {
        rect: rect.snapped(),
        color,
        light: *width,
    };
    draw(&mut SnapshotPen(paint.snapshot), ch, ink)
}

fn place(paint: &Paint, y: f32, run: &mut Option<Run>, next: Run) {
    if next.alone || !run.as_ref().is_some_and(|cur| cur.style == next.style) {
        flush(paint, y, run.take());
    }
    match run.as_mut() {
        _ if next.alone => flush(paint, y, Some(next)),
        Some(active) => {
            active.text.push_str(&next.text);
            active.columns += next.columns;
        }
        None => *run = Some(next),
    }
}

fn cell_text(cell: &Cell, line: Option<&Row>, col: usize, columns: usize) -> String {
    if cell.flags.contains(Flags::HIDDEN) {
        return " ".repeat(columns);
    }
    let mut text = String::from(if cell.ch == NUL_CHAR { ' ' } else { cell.ch });
    if let Some(line) = line {
        text.extend(line.marks(col).chars());
    }
    text
}

pub(super) fn row_links<'a>(paint: &Paint<'a>, row: isize) -> &'a [LinkSpan] {
    let links = paint.links;
    let start = links.partition_point(|span| span.row < row);
    let end = links.partition_point(|span| span.row <= row);
    &links[start..end]
}

fn flush(paint: &Paint, y: f32, run: Option<Run>) {
    let Some(run) = run else { return };
    let area = paint.cell_y(y, run.col, run.columns);
    if !run.text.trim().is_empty() {
        draw_text(paint, &run, area);
    }
    decorate(paint, area, run.style);
}
