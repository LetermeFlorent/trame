use adw::prelude::*;
use trame::workspace::WindowSnapshot;

use super::whole;
use crate::gnome::pixels;

const APP_TITLE: &str = "trame";
const DEFAULT_WIDTH: i32 = 1180;
const DEFAULT_HEIGHT: i32 = 740;
const MIN_WIDTH: i32 = 520;
const MIN_HEIGHT: i32 = 320;

pub(in crate::gnome::window) fn build_gtk_window(
    app: &adw::Application,
    snap: Option<WindowSnapshot>,
) -> (adw::ApplicationWindow, i32, i32) {
    let scales = gtk::gdk::Display::default()
        .map(|display| pixels::display_scales(&display))
        .unwrap_or_else(|| vec![1.0]);
    let (w, h, max) = snap.map_or((DEFAULT_WIDTH, DEFAULT_HEIGHT, false), |s| {
        (
            s.width.max(MIN_WIDTH as u32) as i32,
            s.height.max(MIN_HEIGHT as u32) as i32,
            s.maximized,
        )
    });
    let (w, h) = (
        pixels::snap_to_all(w, &scales),
        pixels::snap_to_all(h, &scales),
    );
    let (min_w, min_h) = (
        pixels::snap_to_all(MIN_WIDTH, &scales),
        pixels::snap_to_all(MIN_HEIGHT, &scales),
    );
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(APP_TITLE)
        .default_width(w)
        .default_height(h)
        .maximized(max)
        .build();
    window.set_size_request(min_w, min_h);
    whole::keep_whole(&window, (min_w, min_h));
    (window, w, h)
}
