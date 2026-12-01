mod bg;
mod boxes;
mod cursor;
mod hover;
pub(super) mod layouts;
mod pictures;
mod preedit;
pub mod strips;
mod style;
mod text;

use gtk::graphene;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use trame::geometry::Rect;
use trame::term::{CursorShape, Screen};
use trame::theme::Theme;
use trame::ui::terminal::links::LinkSpan;
use trame::ui::terminal::{CursorPlace, drawn_rows};

use super::TermView;
use super::metrics::{self, Metrics};
use super::theme::{dressed, fill};
use strips::{RowCells, to_graphene};

pub struct Paint<'a> {
    pub view: &'a TermView,
    pub snapshot: &'a gtk::Snapshot,
    pub theme: &'a Theme,
    pub metrics: &'a Metrics,
    pub links: &'a [LinkSpan],
    pub session_id: u64,
    pub bounds: Rect,
    pub bold_is_bright: bool,
    pub cursor: CursorShape,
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
    let t = std::time::Instant::now();
    draw_inner(view, snapshot);
    crate::gnome::window::timer::dbg_add(3, t);
}
fn draw_inner(view: &TermView, snapshot: &gtk::Snapshot) {
    let imp = view.imp();
    let theme = dressed(view);
    let bounds = Rect::new(0.0, 0.0, view.width() as f32, view.height() as f32);
    let padded = view.compute_bounds(view).unwrap_or(to_graphene(bounds));
    fill(snapshot, theme.terminal, padded);
    let (bold_is_bright, cursor) = look_flags(view);
    let metrics = metrics::device(view);
    let zoom = metrics.zoom;
    let pixels = Rect::new(0.0, 0.0, bounds.width * zoom, bounds.height * zoom);
    let scroll = imp.scroll.get();
    let detect_links = imp.detect_links.get();
    enter_pixels(view, snapshot, zoom);
    layouts::framed(view, &metrics, |id, terminal, cwd| {
        let range = drawn_rows(terminal.screen(), scroll);
        let mut link_cache = imp.links.borrow_mut();
        let links: &[LinkSpan] = if detect_links {
            link_cache.spans(id, terminal, range.clone(), cwd)
        } else {
            &[]
        };
        let paint = Paint {
            view,
            snapshot,
            theme: &theme,
            metrics: &metrics,
            links,
            session_id: id.0,
            bounds: pixels,
            bold_is_bright,
            cursor,
        };
        screen(
            &paint,
            terminal.screen(),
            range,
            (scroll * metrics.height).round(),
        );
    });
    snapshot.restore();
    hover::draw_card(view, snapshot, &theme, bounds);
}

fn look_flags(view: &TermView) -> (bool, CursorShape) {
    let look = view.imp().look.borrow();
    (look.bold_is_bright, look.cursor)
}

fn enter_pixels(view: &TermView, snapshot: &gtk::Snapshot, zoom: f32) {
    snapshot.save();
    snapshot.translate(&snap_offset(view, zoom));
    snapshot.scale(1.0 / zoom, 1.0 / zoom);
}

fn snap_offset(view: &TermView, zoom: f32) -> graphene::Point {
    let Some(root) = view.root() else {
        return graphene::Point::zero();
    };
    let at = view
        .compute_point(&root, &graphene::Point::zero())
        .unwrap_or_else(graphene::Point::zero);
    let scale = view.scale_factor().max(1) as f32;
    let fraction = |value: f32| ((value * scale).round() / scale - value) / zoom;
    graphene::Point::new(fraction(at.x()), fraction(at.y()))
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
    let chosen = screen.cursor().shape_set;
    let place = CursorPlace::locate(screen).map(|place| CursorPlace {
        shape: if chosen { place.shape } else { paint.cursor },
        ..place
    });
    let block = place.filter(|place| place.fills_cell(focused));
    for item in &rows {
        bg::backgrounds(paint, screen, item);
    }
    if let Some(place) = block {
        let area = paint.cell_y(
            place.row as f32 * paint.metrics.height + scroll_y,
            place.col,
            place.columns,
        );
        fill(paint.snapshot, paint.theme.accent, area);
    }
    for item in &rows {
        text::draw_row(paint, screen, item, block);
    }
    pictures::draw_images(paint, screen, &rows);
    if let Some(place) = place.filter(|_| block.is_none()) {
        cursor::outline(paint, place, focused, scroll_y);
    }
    if let Some(place) = place.or_else(|| hidden_cursor(screen)) {
        preedit::draw(paint, place, scroll_y);
    }
}

fn hidden_cursor(screen: &Screen) -> Option<CursorPlace> {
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
