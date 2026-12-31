mod draw;

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use trame::theme::{Appearance, Theme};
use trame::ui::motion::ease_out;

use draw::paint;

const ENTER: f32 = 0.32;
const FADE: f32 = 0.15;
const RISE: f32 = 8.0;
const DROP: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    opacity: f32,
    content: f32,
    shift: f32,
}

#[derive(Clone, Copy)]
struct Frame {
    elapsed: f32,
    look: Look,
}

fn look(elapsed: f32, closed: Option<f32>) -> Look {
    let entered = ease_out(elapsed / ENTER);
    let gone = closed.map_or(0.0, |at| ease_out((elapsed - at) / FADE));
    Look {
        opacity: 1.0 - gone,
        content: entered,
        shift: RISE * (1.0 - entered) + DROP * gone,
    }
}

pub struct Loader {
    ready: Rc<Cell<bool>>,
}

impl Loader {
    pub fn ready(&self) {
        self.ready.set(true);
    }
}

pub fn cover(content: &impl IsA<gtk::Widget>) -> (gtk::Overlay, Loader) {
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(content));
    let area = gtk::DrawingArea::new();
    area.add_css_class("background");
    let theme = Theme::new(appearance());
    let frame = Rc::new(Cell::new(Frame {
        elapsed: 0.0,
        look: look(0.0, None),
    }));
    let shown = Rc::clone(&frame);
    area.set_draw_func(move |_, cr, width, height| {
        paint(cr, (width.into(), height.into()), &theme, shown.get());
    });
    let ready = Rc::new(Cell::new(false));
    let waiting = Rc::clone(&ready);
    let start = Cell::new(None::<i64>);
    let closed = Cell::new(None::<f32>);
    area.add_tick_callback(move |area, clock| {
        let now = clock.frame_time();
        let begin = start.get().unwrap_or(now);
        start.set(Some(begin));
        let elapsed = (now - begin) as f32 / 1_000_000.0;
        if waiting.get() && closed.get().is_none() {
            closed.set(Some(elapsed));
        }
        let look = look(elapsed, closed.get());
        if look.opacity <= 0.0 {
            if let Some(overlay) = area.parent().and_downcast::<gtk::Overlay>() {
                overlay.remove_overlay(area);
            }
            return glib::ControlFlow::Break;
        }
        frame.set(Frame { elapsed, look });
        area.set_opacity(look.opacity.into());
        area.queue_draw();
        glib::ControlFlow::Continue
    });
    overlay.add_overlay(&area);
    (overlay, Loader { ready })
}

fn appearance() -> Appearance {
    match adw::StyleManager::default().is_dark() {
        true => Appearance::Dark,
        false => Appearance::Light,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enters_from_below_and_fades_out_after_close() {
        let start = look(0.0, None);
        assert_eq!(start.content, 0.0);
        assert_eq!(start.shift, RISE);
        let shown = look(ENTER + 1.0, None);
        assert_eq!((shown.opacity, shown.content, shown.shift), (1.0, 1.0, 0.0));
        let leaving = look(2.0, Some(2.0 - FADE / 2.0));
        assert!(leaving.opacity > 0.0 && leaving.opacity < 1.0);
        assert!(leaving.shift > 0.0 && leaving.shift < DROP);
        assert_eq!(look(2.0, Some(2.0 - FADE)).opacity, 0.0);
    }
}
