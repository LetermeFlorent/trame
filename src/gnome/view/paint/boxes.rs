use gtk::prelude::*;
use gtk::{graphene, gsk, pango};
use trame::geometry::{Point, Rect};
use trame::theme::Rgba;
use trame::ui::terminal::boxes::Pen;

use crate::gnome::view::theme::rgba;

pub struct SnapshotPen<'a>(pub &'a gtk::Snapshot);

pub fn light_width(context: &pango::Context, font: &pango::FontDescription) -> f32 {
    let metrics = context.metrics(Some(font), None);
    (metrics.underline_thickness() as f32 / pango::SCALE as f32)
        .round()
        .max(1.0)
}

fn area(rect: Rect) -> graphene::Rect {
    graphene::Rect::new(rect.x, rect.y, rect.width, rect.height)
}

impl Pen for SnapshotPen<'_> {
    fn fill(&mut self, rect: Rect, color: Rgba) {
        self.0.append_color(&rgba(color), &area(rect));
    }

    fn border(&mut self, rect: Rect, color: Rgba, radius: f32, width: f32) {
        let outline = gsk::RoundedRect::from_rect(area(rect), radius);
        self.0
            .append_border(&outline, &[width; 4], &[rgba(color); 4]);
    }

    fn line(&mut self, from: Point, to: Point, width: f32, color: Rgba) {
        let path = gsk::PathBuilder::new();
        path.move_to(from.x, from.y);
        path.line_to(to.x, to.y);
        let bounds = Rect::from_edges(
            from.x.min(to.x),
            from.y.min(to.y),
            from.x.max(to.x),
            from.y.max(to.y),
        );
        self.0
            .push_stroke(&path.to_path(), &gsk::Stroke::new(width));
        self.0
            .append_color(&rgba(color), &area(bounds.inset(-width)));
        self.0.pop();
    }

    fn push_clip(&mut self, rect: Rect) {
        self.0.push_clip(&area(rect));
    }

    fn pop_clip(&mut self) {
        self.0.pop();
    }
}
