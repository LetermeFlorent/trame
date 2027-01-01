use trame::term::{Cell, Screen};
use trame::theme::Rgba;

use super::Paint;
use super::strips::RowCells;
use super::text::style::shown_colors;
use crate::gnome::view::theme::fill;

pub(super) fn backgrounds(paint: &Paint, screen: &Screen, item: &RowCells) {
    let mut run: Option<(usize, usize, Rgba)> = None;
    let flush = |run: Option<(usize, usize, Rgba)>| {
        if let Some((start, end, color)) = run {
            fill(
                paint.snapshot,
                color,
                paint.cell_y(item.y, start, end - start),
            );
        }
    };
    for (col, cell) in item.cells.iter().enumerate() {
        let selected = screen.grid().is_selected_in_view(item.row, col);
        let found = paint.found.at(item.row, col);
        let background = cell_bg(paint, cell, selected, found);
        match (run, background) {
            (Some((start, end, color)), Some(next)) if end == col && color == next => {
                run = Some((start, col + 1, color));
            }
            (_, next) => {
                flush(run);
                run = next.map(|color| (col, col + 1, color));
            }
        }
    }
    flush(run);
}

fn cell_bg(paint: &Paint, cell: &Cell, selected: bool, found: Option<bool>) -> Option<Rgba> {
    let (foreground, background) = shown_colors(paint, cell);
    if selected {
        return Some(foreground);
    }
    if let Some(current) = found {
        return Some(paint.theme.found(current));
    }
    (background != paint.theme.terminal).then_some(background)
}
