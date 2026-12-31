use gtk::graphene;
use gtk::prelude::*;

use super::TermView;
use crate::gnome::pixels;

pub(super) fn enter_pixels(view: &TermView, snapshot: &gtk::Snapshot, zoom: f32) {
    snapshot.save();
    snapshot.translate(&snap_offset(view, zoom));
    snapshot.scale(1.0 / zoom, 1.0 / zoom);
}

fn snap_offset(view: &TermView, zoom: f32) -> graphene::Point {
    let Some(root) = view.root() else {
        return graphene::Point::zero();
    };
    let at = view
        .compute_point(&root, &graphene::Point::zero())
        .unwrap_or_else(graphene::Point::zero);
    let scale = pixels::device_scale(view);
    let fraction = |value: f32| ((value * scale).round() / scale - value) / zoom;
    graphene::Point::new(fraction(at.x()), fraction(at.y()))
}
