use gtk::prelude::*;
use gtk::{gdk, graphene, gsk, pango};
use trame::geometry::Rect;
use trame::theme::Rgba;

use super::{Ink, Op, Sink, draw};
use crate::gnome::view::theme::rgba;

pub fn draw_cell(snapshot: &gtk::Snapshot, ch: char, rect: Rect, color: Rgba, light: f32) -> bool {
    let mut sink = Sink::default();
    let ink = Ink {
        rect: rect.snapped(),
        color,
        light,
    };
    if !draw(&mut sink, ch, ink) {
        return false;
    }
    for op in sink.ops {
        paint(snapshot, op);
    }
    true
}

pub fn light_width(context: &pango::Context, font: &pango::FontDescription) -> f32 {
    let metrics = context.metrics(Some(font), None);
    (metrics.underline_thickness() as f32 / pango::SCALE as f32)
        .round()
        .max(1.0)
}

fn area(rect: Rect) -> graphene::Rect {
    graphene::Rect::new(rect.x, rect.y, rect.width, rect.height)
}

fn color(color: Rgba) -> gdk::RGBA {
    rgba(color)
}

fn paint(snapshot: &gtk::Snapshot, op: Op) {
    match op {
        Op::Fill(rect, fill) => snapshot.append_color(&color(fill), &area(rect)),
        Op::Border {
            rect,
            color: ink,
            radius,
            width,
        } => {
            let outline = gsk::RoundedRect::from_rect(area(rect), radius);
            snapshot.append_border(&outline, &[width; 4], &[color(ink); 4]);
        }
        Op::Line {
            from,
            to,
            width,
            color: ink,
        } => {
            let path = gsk::PathBuilder::new();
            path.move_to(from.x, from.y);
            path.line_to(to.x, to.y);
            let bounds = Rect::from_edges(
                from.x.min(to.x),
                from.y.min(to.y),
                from.x.max(to.x),
                from.y.max(to.y),
            );
            snapshot.push_stroke(&path.to_path(), &gsk::Stroke::new(width));
            snapshot.append_color(&color(ink), &area(bounds.inset(-width)));
            snapshot.pop();
        }
        Op::PushClip(rect) => snapshot.push_clip(&area(rect)),
        Op::PopClip => snapshot.pop(),
    }
}
