use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;

const CHEVRON_SIZE: i32 = 14;
const CHEVRON_VIEW: f64 = 24.0;
const CHEVRON_STROKE: f64 = 2.0;

pub(super) fn chevron(folded: Rc<Cell<bool>>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(CHEVRON_SIZE)
        .content_height(CHEVRON_SIZE)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .build();
    area.set_draw_func(move |area, cr, width, height| {
        let color = area.color();
        let side = f64::from(width.min(height)) / CHEVRON_VIEW;
        cr.scale(side, side);
        cr.set_source_rgba(
            f64::from(color.red()),
            f64::from(color.green()),
            f64::from(color.blue()),
            f64::from(color.alpha()),
        );
        cr.set_line_width(CHEVRON_STROKE);
        cr.set_line_cap(gtk::cairo::LineCap::Round);
        cr.set_line_join(gtk::cairo::LineJoin::Round);
        let points = match folded.get() {
            true => [(9.0, 18.0), (15.0, 12.0), (9.0, 6.0)],
            false => [(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)],
        };
        cr.move_to(points[0].0, points[0].1);
        cr.line_to(points[1].0, points[1].1);
        cr.line_to(points[2].0, points[2].1);
        let _ = cr.stroke();
    });
    area
}
