use gtk::{graphene, pango};
use trame::term::{Cell, Color, Flags};
use trame::theme::Rgba;
use trame::ui::terminal::colors;

use super::curl::curl;
use crate::gnome::view::paint::Paint;
use crate::gnome::view::theme::fill;

const BRIGHT_OFFSET: u8 = 8;
const DOUBLE_GAP: f32 = 2.0;

#[derive(Clone, Copy)]
pub enum Over {
    Cursor,
    Selection,
    Found,
    Nothing,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Style {
    pub color: Rgba,
    pub bold: bool,
    pub italic: bool,
    pub underline: pango::Underline,
    pub strike: bool,
}

pub fn underline_kind(flags: Flags, linked: bool) -> pango::Underline {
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

pub fn shown_colors(paint: &Paint, cell: &Cell) -> (Rgba, Rgba) {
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

pub fn style(paint: &Paint, cell: &Cell, over: Over, linked: bool) -> Style {
    let (fg, bg) = shown_colors(paint, cell);
    Style {
        color: match over {
            Over::Cursor => paint.theme.terminal.with_alpha(1.0),
            Over::Selection => bg.with_alpha(1.0),
            Over::Found => paint.theme.found(true).ink(),
            Over::Nothing => fg,
        },
        bold: cell.flags.contains(Flags::BOLD),
        italic: cell.flags.contains(Flags::ITALIC),
        underline: underline_kind(cell.flags, linked),
        strike: cell.flags.contains(Flags::STRIKE) && !cell.flags.contains(Flags::HIDDEN),
    }
}

pub fn font(paint: &Paint, style: Style) -> pango::FontDescription {
    let mut desc = paint.metrics.font.clone();
    if style.bold {
        desc.set_weight(pango::Weight::Bold);
    }
    if style.italic {
        desc.set_style(pango::Style::Italic);
    }
    desc
}

pub fn attributes(paint: &Paint) -> pango::AttrList {
    let list = pango::AttrList::new();
    let spacing = (paint.metrics.spacing * pango::SCALE as f32).round() as i32;
    list.insert(pango::AttrInt::new_letter_spacing(spacing));
    list
}

pub fn decorate(paint: &Paint, area: graphene::Rect, style: Style) {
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

#[cfg(test)]
mod tests {
    use gtk::pango;
    use trame::term::Flags;

    use super::underline_kind;

    #[test]
    fn hidden_cells_draw_no_underline() {
        let mut hidden = Flags::HIDDEN;
        hidden.insert(Flags::CURLY_UNDERLINE);
        assert_eq!(underline_kind(hidden, true), pango::Underline::None);
        assert_eq!(
            underline_kind(Flags::CURLY_UNDERLINE, false),
            pango::Underline::Error
        );
    }
}
