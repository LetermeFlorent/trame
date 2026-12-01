use gtk::graphene;
use trame::term::{CursorShape, Screen};
use trame::ui::terminal::CursorPlace;

use super::Paint;
use crate::gnome::view::theme::fill;

const BAR_RATIO: f32 = 1.0 / 7.0;
const HOLLOW_STROKE: f32 = 1.0;

pub fn outline(paint: &Paint, place: CursorPlace, focused: bool, scroll_y: f32) {
    let top = place.row as f32 * paint.metrics.height + scroll_y;
    let cell = paint.cell_y(top, place.col, place.columns);
    let (x, y, width, height) = (cell.x(), cell.y(), cell.width(), cell.height());
    let edges = match place.shape {
        CursorShape::Bar => vec![(x, y, thickness(width), height)],
        CursorShape::Underline => {
            let line = thickness(height);
            vec![(x, y + height - line, width, line)]
        }
        CursorShape::Block if !focused => hollow(x, y, width, height),
        CursorShape::Block => Vec::new(),
    };
    for (x, y, width, height) in edges {
        fill(
            paint.snapshot,
            paint.theme.accent,
            graphene::Rect::new(x, y, width, height),
        );
    }
}

fn thickness(size: f32) -> f32 {
    (size * BAR_RATIO).round().max(1.0)
}

fn hollow(x: f32, y: f32, width: f32, height: f32) -> Vec<(f32, f32, f32, f32)> {
    let stroke = HOLLOW_STROKE;
    vec![
        (x, y, width, stroke),
        (x, y + height - stroke, width, stroke),
        (x, y, stroke, height),
        (x + width - stroke, y, stroke, height),
    ]
}

pub fn place(screen: &Screen, fallback: CursorShape) -> Option<CursorPlace> {
    let chosen = screen.cursor().shape_set;
    CursorPlace::locate(screen).map(|place| CursorPlace {
        shape: if chosen { place.shape } else { fallback },
        ..place
    })
}

pub fn hidden(screen: &Screen) -> Option<CursorPlace> {
    let view = screen.cursor();
    let grid = screen.grid();
    let row = view.row + grid.display_offset();
    (row < grid.rows() && grid.cols() > 0).then(|| CursorPlace {
        row,
        col: view.col.min(grid.cols() - 1),
        columns: 1,
        shape: view.shape,
    })
}
