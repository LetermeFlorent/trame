use gtk::prelude::*;
use gtk::{graphene, pango};

use super::style::{attributes, font};
use super::{Paint, Run};
use crate::gnome::view::paint::strips::fit_scale;
use crate::gnome::view::theme::rgba;

fn layout(paint: &Paint, run: &Run) -> pango::Layout {
    let layout = paint.view.create_pango_layout(Some(&run.text));
    layout.set_font_description(Some(&font(paint, run.style)));
    if run.text.is_ascii() {
        layout.set_attributes(Some(&attributes(paint)));
    }
    layout
}

pub(super) fn draw_text(paint: &Paint, run: &Run, area: graphene::Rect) {
    let layout = layout(paint, run);
    let m = paint.metrics;
    let fitted = if run.text.is_ascii() {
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
