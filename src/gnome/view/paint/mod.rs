mod bg;
mod boxes;
mod cursor;
mod hover;
mod origin;
mod pictures;
mod preedit;
mod rows;
pub mod strips;
mod text;

use std::cell::OnceCell;

use gtk::graphene;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use trame::geometry::Rect;
use trame::term::{CursorShape, Highlights, Screen};
use trame::theme::Theme;
use trame::ui::terminal::drawn_rows;
use trame::ui::terminal::links::LinkSpan;

use super::metrics::{self, Metrics};
use super::theme::{dressed, fill};
use super::{TermView, live};
use rows::Look;
pub(super) use rows::RowCache;
use strips::{RowCells, to_graphene};

#[derive(Clone, Copy)]
pub struct Paint<'a> {
    pub view: &'a TermView,
    pub snapshot: &'a gtk::Snapshot,
    pub theme: &'a Theme,
    pub metrics: &'a Metrics,
    pub links: &'a [LinkSpan],
    pub found: &'a Highlights,
    pub session_id: u64,
    pub bounds: Rect,
    pub bold_is_bright: bool,
    pub cursor: CursorShape,
    pub box_light: &'a OnceCell<f32>,
}

impl Paint<'_> {
    pub fn cell_y(&self, y: f32, col: usize, columns: usize) -> graphene::Rect {
        graphene::Rect::new(
            col as f32 * self.metrics.width,
            y,
            columns as f32 * self.metrics.width,
            self.metrics.height,
        )
    }
}

pub fn draw(view: &TermView, snapshot: &gtk::Snapshot) {
    let imp = view.imp();
    let theme = dressed(view);
    let bounds = Rect::new(0.0, 0.0, view.width() as f32, view.height() as f32);
    backdrop(view, snapshot, &theme, bounds);
    let (bold_is_bright, cursor) = look_flags(view);
    let metrics = metrics::device(view);
    let zoom = metrics.zoom;
    let pixels = Rect::new(0.0, 0.0, bounds.width * zoom, bounds.height * zoom);
    let scroll = imp.scroll.get();
    let scroll_y = (scroll * metrics.height).round();
    origin::enter_pixels(view, snapshot, zoom);
    let box_light = OnceCell::new();
    let look = Look::new(view, &theme, &metrics, bold_is_bright);
    live::with_terminal(view, |id, terminal, cwd| {
        let range = drawn_rows(terminal.screen(), scroll);
        let mut link_cache = imp.links.borrow_mut();
        let links: &[LinkSpan] = if imp.detect_links.get() {
            link_cache.spans(id, terminal, range.clone(), cwd)
        } else {
            &[]
        };
        let found = Highlights::of(terminal.screen(), range.clone());
        let paint = Paint {
            view,
            snapshot,
            theme: &theme,
            metrics: &metrics,
            links,
            found: &found,
            session_id: id.0,
            bounds: pixels,
            bold_is_bright,
            cursor,
            box_light: &box_light,
        };
        imp.rows.borrow_mut().begin(look);
        screen(&paint, terminal.screen(), range, scroll_y);
    });
    snapshot.restore();
    hover::draw_card(view, snapshot, &theme, bounds);
}

fn backdrop(view: &TermView, snapshot: &gtk::Snapshot, theme: &Theme, bounds: Rect) {
    let padded = view.compute_bounds(view).unwrap_or(to_graphene(bounds));
    fill(snapshot, theme.terminal, padded);
}

fn look_flags(view: &TermView) -> (bool, CursorShape) {
    let look = view.imp().look.borrow();
    (look.bold_is_bright, look.cursor)
}

fn screen(paint: &Paint, screen: &Screen, range: std::ops::Range<isize>, scroll_y: f32) {
    let grid = screen.grid();
    let rows: Vec<RowCells> = range
        .filter_map(|row| {
            let line = grid.view_row(row)?;
            Some(RowCells {
                row,
                y: row as f32 * paint.metrics.height + scroll_y,
                cells: &line.cells()[..grid.cols().min(line.len())],
            })
        })
        .collect();
    let focused = paint.view.has_focus();
    let place = cursor::place(screen, paint.cursor);
    let block = place.filter(|place| place.fills_cell(focused));
    let drawn = rows::drawn(paint, screen, &rows, block);
    for (row, item) in drawn.iter().zip(&rows) {
        rows::put(paint, row.under.as_ref(), item.y);
    }
    if let Some(place) = block {
        let area = paint.cell_y(
            place.row as f32 * paint.metrics.height + scroll_y,
            place.col,
            place.columns,
        );
        fill(paint.snapshot, paint.theme.accent, area);
    }
    for (row, item) in drawn.iter().zip(&rows) {
        rows::put(paint, row.over.as_ref(), item.y);
    }
    pictures::draw_images(paint, screen, &rows);
    if let Some(place) = place.filter(|_| block.is_none()) {
        cursor::outline(paint, place, focused, scroll_y);
    }
    if let Some(place) = place.or_else(|| cursor::hidden(screen)) {
        preedit::draw(paint, place, scroll_y);
    }
}
