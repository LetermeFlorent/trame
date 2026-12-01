use std::cell::OnceCell;

use gtk::prelude::*;
use gtk::{graphene, pango};
use trame::geometry::Rect;
use trame::term::grid::Row;
use trame::term::{Cell, Flags, Screen};
use trame::theme::Rgba;
use trame::ui::terminal::CursorPlace;
use trame::ui::terminal::links::LinkSpan;

use super::Paint;
use super::boxes;
use super::strips::{RowCells, fit_scale};
use super::style::{Style, attributes, decorate, font, style};
use crate::gnome::view::theme::rgba;

const NUL_CHAR: char = '\0';

struct Run {
    col: usize,
    columns: usize,
    text: String,
    style: Style,
}

pub fn draw_row(paint: &Paint, screen: &Screen, item: &RowCells, block: Option<CursorPlace>) {
    let line = screen.grid().view_row(item.row);
    let links = row_links(paint.links, item.row);
    let mut run: Option<Run> = None;
    let light = OnceCell::new();
    for (col, cell) in item.cells.iter().enumerate() {
        if cell.flags.contains(Flags::WIDE_SPACER) {
            continue;
        }
        if cell.flags.contains(Flags::IMAGE) {
            flush(paint, item.y, run.take());
            continue;
        }
        let under = usize::try_from(item.row)
            .ok()
            .is_some_and(|r| block.is_some_and(|place| place.covers(r, col)));
        let linked = links.iter().any(|span| span.covers(col));
        let selected = screen.grid().is_selected_in_view(item.row, col);
        let next_style = style(paint, cell, under, linked, selected);
        let columns = usize::from(cell.columns());
        if boxes::is_drawn(cell.ch) && !cell.flags.contains(Flags::HIDDEN) {
            flush(paint, item.y, run.take());
            let area = paint.cell_y(item.y, col, columns);
            if draw_box(paint, area, cell.ch, next_style.color, &light) {
                decorate(paint, area, next_style);
                continue;
            }
        }
        let text = cell_text(cell, line, col, columns);
        let alone = !text.is_ascii() || cell.flags.contains(Flags::WIDE);
        let next = Run {
            col,
            columns,
            text,
            style: next_style,
        };
        place(paint, item.y, &mut run, next, alone);
    }
    flush(paint, item.y, run);
}

fn draw_box(
    paint: &Paint,
    area: graphene::Rect,
    ch: char,
    color: Rgba,
    light: &OnceCell<f32>,
) -> bool {
    let width =
        light.get_or_init(|| boxes::light_width(&paint.view.pango_context(), &paint.metrics.font));
    let rect = Rect::new(area.x(), area.y(), area.width(), area.height());
    boxes::draw_cell(paint.snapshot, ch, rect, color, *width)
}

fn place(paint: &Paint, y: f32, run: &mut Option<Run>, next: Run, alone: bool) {
    if alone || !run.as_ref().is_some_and(|cur| cur.style == next.style) {
        flush(paint, y, run.take());
    }
    match run.as_mut() {
        _ if alone => flush(paint, y, Some(next)),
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

fn row_links(links: &[LinkSpan], row: isize) -> &[LinkSpan] {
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

fn draw_text(paint: &Paint, run: &Run, area: graphene::Rect) {
    let layout = paint.view.create_pango_layout(Some(&run.text));
    layout.set_font_description(Some(&font(paint, run.style)));
    let m = paint.metrics;
    let fitted = if run.text.is_ascii() {
        layout.set_attributes(Some(&attributes(paint)));
        None
    } else {
        let (ink, logical) = layout.pixel_extents();
        let scale = fit_scale(
            (logical.width() as f32, ink.height() as f32),
            (area.width(), m.height),
        );
        (scale < 1.0).then_some((scale, ink, logical))
    };
    let snapshot = paint.snapshot;
    snapshot.save();
    if let Some((scale, ink, logical)) = fitted {
        let x = area.x() + (area.width() - logical.width() as f32 * scale) / 2.0;
        let y = area.y() + (m.height - ink.height() as f32 * scale) / 2.0 - ink.y() as f32 * scale;
        snapshot.translate(&graphene::Point::new(x, y));
        snapshot.scale(scale, scale);
    } else {
        let baseline = layout.baseline() as f32 / pango::SCALE as f32;
        let y = area.y() + m.inset.1 + m.ascent - baseline;
        snapshot.translate(&graphene::Point::new(area.x() + m.inset.0, y));
    }
    snapshot.append_layout(&layout, &rgba(run.style.color));
    snapshot.restore();
}
