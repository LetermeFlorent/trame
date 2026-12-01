use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, graphene, pango};
use trame::ui::terminal::CursorPlace;

use super::Paint;
use crate::gnome::view::theme::{fill, rgba};

pub fn draw(paint: &Paint, place: CursorPlace, scroll_y: f32) {
    let m = paint.metrics;
    let cell = paint.cell_y(place.row as f32 * m.height + scroll_y, place.col, 1);
    let imp = paint.view.imp();
    let im = &imp.im;
    let zoom = m.zoom;
    let spot = (
        (cell.x() / zoom) as i32,
        (cell.y() / zoom) as i32,
        (cell.width() / zoom).ceil() as i32,
        (cell.height() / zoom).ceil() as i32,
    );
    if paint.view.has_focus() && imp.im_spot.replace(Some(spot)) != Some(spot) {
        im.set_cursor_location(&gdk::Rectangle::new(spot.0, spot.1, spot.2, spot.3));
    }
    let (text, attrs, _) = im.preedit_string();
    if text.is_empty() {
        return;
    }
    let layout = paint.view.create_pango_layout(Some(&text));
    layout.set_font_description(Some(&m.font));
    layout.set_attributes(Some(&attrs));
    let width = (layout.pixel_size().0 as f32).max(cell.width());
    let area = graphene::Rect::new(cell.x(), cell.y(), width, cell.height());
    fill(paint.snapshot, paint.theme.terminal, area);
    let baseline = layout.baseline() as f32 / pango::SCALE as f32;
    let snapshot = paint.snapshot;
    snapshot.save();
    snapshot.translate(&graphene::Point::new(
        cell.x() + m.inset.0,
        cell.y() + m.inset.1 + m.ascent - baseline,
    ));
    snapshot.append_layout(&layout, &rgba(paint.theme.foreground));
    snapshot.restore();
}
