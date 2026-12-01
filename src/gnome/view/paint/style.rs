use std::f32::consts::FRAC_1_SQRT_2;

use gtk::prelude::*;
use gtk::{graphene, gsk, pango};
use trame::term::{Cell, Color, Flags};
use trame::theme::Rgba;
use trame::ui::terminal::colors;

use super::Paint;
use crate::gnome::view::metrics::curl_rise;
use crate::gnome::view::theme::{fill, rgba};

const BRIGHT_OFFSET: u8 = 8;
const DOUBLE_GAP: f32 = 2.0;
const CURL_MARGIN: f32 = 1.0;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Style {
    pub color: Rgba,
    pub bold: bool,
    pub italic: bool,
    pub underline: pango::Underline,
    pub strike: bool,
}

pub(super) fn underline_kind(flags: Flags, linked: bool) -> pango::Underline {
    if flags.contains(Flags::HIDDEN) {
        pango::Underline::None
    } else if flags.contains(Flags::CURLY_UNDERLINE) {
        pango::Underline::Error
    } else if flags.contains(Flags::DOUBLE_UNDERLINE) {
        pango::Underline::Double
    } else if linked || flags.intersects(Flags::ANY_UNDERLINE) {
        pango::Underline::Single
    } else {
        pango::Underline::None
    }
}

pub(super) fn shown_colors(paint: &Paint, cell: &Cell) -> (Rgba, Rgba) {
    let mut shown = *cell;
    shown.flags.remove(Flags::HIDDEN);
    if paint.bold_is_bright
        && cell.flags.contains(Flags::BOLD)
        && let Color::Indexed(index @ 0..BRIGHT_OFFSET) = cell.fg
    {
        shown.fg = Color::Indexed(index + BRIGHT_OFFSET);
    }
    colors(paint.theme, &shown)
}

pub(super) fn style(
    paint: &Paint,
    cell: &Cell,
    under_cursor: bool,
    linked: bool,
    selected: bool,
) -> Style {
    let (fg, bg) = shown_colors(paint, cell);
    Style {
        color: match (under_cursor, selected) {
            (true, _) => paint.theme.terminal.with_alpha(1.0),
            (false, true) => bg.with_alpha(1.0),
            (false, false) => fg,
        },
        bold: cell.flags.contains(Flags::BOLD),
        italic: cell.flags.contains(Flags::ITALIC),
        underline: underline_kind(cell.flags, linked),
        strike: cell.flags.contains(Flags::STRIKE) && !cell.flags.contains(Flags::HIDDEN),
    }
}

pub(super) fn font(paint: &Paint, style: Style) -> pango::FontDescription {
    let mut desc = paint.metrics.font.clone();
    if style.bold {
        desc.set_weight(pango::Weight::Bold);
    }
    if style.italic {
        desc.set_style(pango::Style::Italic);
    }
    desc
}

pub(super) fn attributes(paint: &Paint) -> pango::AttrList {
    let list = pango::AttrList::new();
    let spacing = (paint.metrics.spacing * pango::SCALE as f32).round() as i32;
    list.insert(pango::AttrInt::new_letter_spacing(spacing));
    list
}

pub(super) fn decorate(paint: &Paint, area: graphene::Rect, style: Style) {
    let m = paint.metrics;
    let bar = |y: f32| {
        let line = graphene::Rect::new(area.x(), area.y() + y, area.width(), m.line);
        fill(paint.snapshot, style.color, line);
    };
    match style.underline {
        pango::Underline::Single => bar(m.underline),
        pango::Underline::Double => {
            bar(m.double_underline);
            bar(m.double_underline + DOUBLE_GAP * m.line);
        }
        pango::Underline::Error => curl(paint, area, style.color),
        _ => {}
    }
    if style.strike {
        bar(m.strike);
    }
}

fn curl(paint: &Paint, area: graphene::Rect, color: Rgba) {
    let m = paint.metrics;
    let height = 2.0 * curl_rise(m.width) + m.line;
    let (middle, top, tall) = curl_band(area.y() + m.curl, height);
    let cells = (area.width() / m.width).round().max(1.0) as usize;
    let stroke = gsk::Stroke::new(m.line);
    let color = rgba(color);
    let clip = graphene::Rect::new(area.x(), top, area.width(), tall);
    paint.snapshot.push_clip(&clip);
    for cell in 0..cells {
        let builder = gsk::PathBuilder::new();
        let [start, rise, half, fall, end] =
            wave(area.x() + cell as f32 * m.width, m.width, middle);
        builder.move_to(start.0, start.1);
        builder.conic_to(rise.0, rise.1, half.0, half.1, FRAC_1_SQRT_2);
        builder.conic_to(fall.0, fall.1, end.0, end.1, FRAC_1_SQRT_2);
        paint
            .snapshot
            .append_stroke(&builder.to_path(), &stroke, &color);
    }
    paint.snapshot.pop();
}

pub(super) fn curl_band(top: f32, height: f32) -> (f32, f32, f32) {
    let whole = height.floor();
    (
        top + whole / 2.0 + CURL_MARGIN,
        (top - CURL_MARGIN).floor(),
        whole + 3.0 * CURL_MARGIN,
    )
}

pub(super) fn wave(x: f32, width: f32, middle: f32) -> [(f32, f32); 5] {
    let quarter = width / 4.0;
    [
        (x, middle),
        (x + quarter, middle - quarter),
        (x + 2.0 * quarter, middle),
        (x + 3.0 * quarter, middle + quarter),
        (x + width, middle),
    ]
}
