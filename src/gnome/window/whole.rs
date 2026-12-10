use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gdk, glib};

use crate::gnome::pixels::{device_scale, display_scales, snap_up_to_all, whole_step};

const SETTLE: Duration = Duration::from_millis(200);
const MAIN_CLASS: &str = "trame-main";
const SHADOW_REACH: i32 = 30;
const FLOATING: &str = "window.csd.trame-main:not(.maximized):not(.fullscreen):not(.tiled):not(.tiled-top):not(.tiled-left):not(.tiled-right):not(.tiled-bottom)";

pub fn keep_whole(window: &adw::ApplicationWindow, least: (i32, i32)) {
    window.add_css_class(MAIN_CLASS);
    install_reach(&WidgetExt::display(window));
    window.connect_realize(move |window| {
        let Some(surface) = window.surface() else {
            return;
        };
        let pending = Rc::new(RefCell::new(None::<glib::SourceId>));
        let asked = Rc::new(Cell::new((0, 0)));
        let weak = window.downgrade();
        let wake = move || {
            let Some(window) = weak.upgrade() else {
                return;
            };
            if let Some(old) = pending.borrow_mut().take() {
                old.remove();
            }
            let (done, asked) = (Rc::clone(&pending), Rc::clone(&asked));
            let id = glib::timeout_add_local_once(SETTLE, move || {
                done.borrow_mut().take();
                align(&window, least, &asked);
            });
            *pending.borrow_mut() = Some(id);
        };
        let wake = Rc::new(wake);
        let on_layout = Rc::clone(&wake);
        surface.connect_layout(move |_, _, _| on_layout());
        surface.connect_notify_local(Some("scale"), move |_, _| wake());
    });
}

fn install_reach(display: &gdk::Display) {
    thread_local! {
        static INSTALLED: Cell<bool> = const { Cell::new(false) };
    }
    let css = reach_css(&display_scales(display));
    if css.is_empty() || INSTALLED.replace(true) {
        return;
    }
    let provider = gtk::CssProvider::new();
    provider.load_from_string(&css);
    gtk::style_context_add_provider_for_display(
        display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

pub fn reach_css(scales: &[f32]) -> String {
    let reach = snap_up_to_all(SHADOW_REACH, scales);
    if reach == SHADOW_REACH && scales.iter().all(|scale| whole_step(*scale) == 1) {
        return String::new();
    }
    format!(
        "{FLOATING} {{ box-shadow: 0 0 14px 5px RGB(0 0 0 / 15%), 0 0 5px 2px RGB(0 0 0 / 10%), 0 0 0 1px RGB(0 0 0 / 5%), 0 0 0 {reach}px transparent; }}\n\
{FLOATING}:backdrop {{ box-shadow: 0 0 14px 5px transparent, 0 0 10px 5px RGB(0 0 0 / 8%), 0 0 0 1px RGB(0 0 0 / 5%), 0 0 0 {reach}px transparent; }}\n"
    )
}

fn align(window: &adw::ApplicationWindow, least: (i32, i32), asked: &Cell<(i32, i32)>) {
    if window.is_maximized() || window.is_fullscreen() || tiled(window) {
        return;
    }
    let scale = device_scale(window);
    let (x, y) = window.surface_transform();
    let offset = (x.round() as i32, y.round() as i32);
    let size = (window.width(), window.height());
    let target = whole_size(size, offset, scale, least);
    if target != size && target != asked.get() {
        asked.set(target);
        window.set_default_size(target.0, target.1);
    }
}

fn tiled(window: &adw::ApplicationWindow) -> bool {
    let Some(toplevel) = window.surface().and_downcast::<gdk::Toplevel>() else {
        return false;
    };
    toplevel.state().intersects(
        gdk::ToplevelState::TILED
            | gdk::ToplevelState::TOP_TILED
            | gdk::ToplevelState::BOTTOM_TILED
            | gdk::ToplevelState::LEFT_TILED
            | gdk::ToplevelState::RIGHT_TILED,
    )
}

pub fn whole_size(
    size: (i32, i32),
    offset: (i32, i32),
    scale: f32,
    least: (i32, i32),
) -> (i32, i32) {
    let step = whole_step(scale);
    let axis = |size: i32, offset: i32, least: i32| {
        let edge = size + offset;
        let nearest = (edge as f32 / step as f32).round() as i32 * step - offset;
        let mut fitted = nearest;
        while fitted < least {
            fitted += step;
        }
        fitted
    };
    (
        axis(size.0, offset.0, least.0),
        axis(size.1, offset.1, least.1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_whole(edge: i32, scale: f32) -> bool {
        let device = edge as f32 * scale;
        (device - device.round()).abs() < 0.001
    }

    #[test]
    fn a_mouse_resized_height_lands_on_a_whole_device_pixel() {
        for scale in [1.25, 1.5, 1.75] {
            for offset in 0..8 {
                for height in 320..900 {
                    let (_, fitted) = whole_size((800, height), (0, offset), scale, (0, 320));
                    assert!(
                        is_whole(fitted + offset, scale),
                        "{height}+{offset} at {scale}"
                    );
                    assert!((fitted - height).abs() <= whole_step(scale));
                    assert!(fitted >= 320);
                }
            }
        }
    }

    #[test]
    fn the_shadow_reach_is_a_whole_device_size_on_every_monitor() {
        assert!(reach_css(&[1.0, 2.0]).is_empty());
        let css = reach_css(&[1.25, 1.5]);
        assert!(css.contains("0 0 0 32px transparent"), "{css}");
        assert!(reach_css(&[1.5]).contains("0 0 0 30px transparent"));
    }

    #[test]
    fn whole_scales_keep_every_size() {
        assert_eq!(whole_size((801, 603), (3, 5), 1.0, (520, 320)), (801, 603));
        assert_eq!(whole_size((801, 603), (3, 5), 2.0, (520, 320)), (801, 603));
    }

    #[test]
    fn the_minimum_is_never_undercut() {
        assert_eq!(whole_size((520, 320), (0, 0), 1.25, (521, 321)).1, 324);
        assert!(whole_size((10, 10), (0, 0), 1.25, (520, 320)).0 >= 520);
    }
}
