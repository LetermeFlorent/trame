use super::lines::spans;
use super::{HEAVY_WIDTH, Ink, Pen};
use crate::geometry::{Point, Rect};

const DASH_RATIO: f32 = 0.6;
const HORIZONTAL_MASK: u16 = 0x0F00;
const HEAVY_MASK: u16 = 0x2222;
const UP_MASK: u16 = 0xF000;
const ARC_REACH: f32 = 2.0;

pub fn draw_dashes(pen: &mut impl Pen, code: u16, count: u8, ink: Ink) {
    let Ink { rect, color, light } = ink;
    let horizontal = code & HORIZONTAL_MASK != 0;
    let heavy = code & HEAVY_MASK != 0;
    let thickness = if heavy { light * HEAVY_WIDTH } else { light };
    let length = if horizontal { rect.width } else { rect.height };
    let slot = length / f32::from(count);
    let dash = (slot * DASH_RATIO).round().max(1.0);
    let (xs, ys) = spans(rect);
    for index in 0..count {
        let offset = (f32::from(index) * slot + (slot - dash) / 2.0).round();
        let stroke = if horizontal {
            Rect::new(rect.x + offset, ys.centered(thickness), dash, thickness)
        } else {
            Rect::new(xs.centered(thickness), rect.y + offset, thickness, dash)
        };
        pen.fill(stroke, color);
    }
}

pub fn draw_arc(pen: &mut impl Pen, code: u16, ink: Ink) {
    let Ink { rect, color, light } = ink;
    let up = code & UP_MASK != 0;
    let right = code & HORIZONTAL_MASK != 0;
    let (xs, ys) = spans(rect);
    let (x, y) = (xs.centered(light), ys.centered(light));
    let reach_x = rect.width * ARC_REACH;
    let reach_y = rect.height * ARC_REACH;
    let (left, right_edge) = if right {
        (x, x + reach_x)
    } else {
        (x + light - reach_x, x + light)
    };
    let (top, bottom) = if up {
        (y + light - reach_y, y + light)
    } else {
        (y, y + reach_y)
    };
    let radius = (rect.width.min(rect.height) / 2.0).round();
    pen.push_clip(rect);
    pen.border(
        Rect::from_edges(left, top, right_edge, bottom),
        color,
        radius,
        light,
    );
    pen.pop_clip();
}

pub fn draw_diagonals(pen: &mut impl Pen, ink: Ink, rising: bool, falling: bool) {
    let Ink { rect, color, light } = ink;
    pen.push_clip(rect);
    if rising {
        pen.line(
            Point::new(rect.x, rect.bottom()),
            Point::new(rect.right(), rect.y),
            light,
            color,
        );
    }
    if falling {
        pen.line(
            Point::new(rect.x, rect.y),
            Point::new(rect.right(), rect.bottom()),
            light,
            color,
        );
    }
    pen.pop_clip();
}
