mod arm;
mod blocks;
mod lines;
mod render;
mod shapes;
mod table;

use trame::geometry::{Point, Rect};
use trame::theme::Rgba;

use table::Special;

pub use render::{draw_cell, light_width};

const HEAVY_WIDTH: f32 = 2.0;

#[derive(Clone, Copy)]
struct Ink {
    rect: Rect,
    color: Rgba,
    light: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
    Fill(Rect, Rgba),
    Border {
        rect: Rect,
        color: Rgba,
        radius: f32,
        width: f32,
    },
    Line {
        from: Point,
        to: Point,
        width: f32,
        color: Rgba,
    },
    PushClip(Rect),
    PopClip,
}

#[derive(Default)]
struct Sink {
    ops: Vec<Op>,
}

impl Sink {
    fn fill(&mut self, rect: Rect, color: Rgba) {
        self.ops.push(Op::Fill(rect, color));
    }

    fn border(&mut self, rect: Rect, color: Rgba, radius: f32, width: f32) {
        self.ops.push(Op::Border {
            rect,
            color,
            radius,
            width,
        });
    }

    fn line(&mut self, from: Point, to: Point, width: f32, color: Rgba) {
        self.ops.push(Op::Line {
            from,
            to,
            width,
            color,
        });
    }

    fn push_clip(&mut self, rect: Rect) {
        self.ops.push(Op::PushClip(rect));
    }

    fn pop_clip(&mut self) {
        self.ops.push(Op::PopClip);
    }
}

pub fn is_drawn(ch: char) -> bool {
    matches!(u32::from(ch), 0x2500..=0x259F)
}

fn draw(sink: &mut Sink, ch: char, ink: Ink) -> bool {
    if blocks::draw_block(sink, ch, ink.rect, ink.color) {
        return true;
    }
    let Some(code) = table::line_code(ch) else {
        return false;
    };
    match table::special(ch) {
        Some(Special::Dashed(count)) => shapes::draw_dashes(sink, code, count, ink),
        Some(Special::Arc) => shapes::draw_arc(sink, code, ink),
        Some(Special::Diagonal { rising, falling }) => {
            shapes::draw_diagonals(sink, ink, rising, falling);
        }
        None => lines::draw_lines(sink, code, ink),
    }
    true
}

#[cfg(test)]
mod tests;
