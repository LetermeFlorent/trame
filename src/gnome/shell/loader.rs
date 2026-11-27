use std::cell::Cell;
use std::f64::consts::TAU;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{cairo, glib};
use trame::theme::{Appearance, Rgba, Theme};
use trame::ui::motion::ease_out;

const ENTER: f32 = 0.32;
const FADE: f32 = 0.35;
const MIN_SHOW: f32 = 0.7;
const RISE: f32 = 8.0;
const DROP: f32 = 6.0;
const LOGO: f64 = 72.0;
const LOGO_GAP: f64 = 30.0;
const BAR_GAP: f64 = 42.0;
const BAR_WIDTH: f64 = 220.0;
const BAR_HEIGHT: f64 = 4.0;
const RING_RADIUS: f64 = 11.0;
const DOT_RADIUS: f64 = 2.25;
const DOTS: usize = 10;
const TURN_SECONDS: f64 = 1.1;
const FAINTEST_DOT: f64 = 0.12;
const SWEEP_SECONDS: f64 = 1.4;
const SWEEP_SHARE: f64 = 0.3;
const TRACK_ALPHA: f64 = 0.2;
const VIEW: f64 = 240.0;
const THREAD: f64 = 28.0;
const WARP: Rgba = Rgba::hex(0x3b7ddd);
const WEFT: Rgba = Rgba::hex(0xe8a33d);

struct Strand {
    vertical: bool,
    across: f64,
    from: f64,
    to: f64,
    round_start: bool,
}

const fn strand(vertical: bool, across: f64, from: f64, to: f64, round_start: bool) -> Strand {
    Strand {
        vertical,
        across,
        from,
        to,
        round_start,
    }
}

const STRANDS: [Strand; 8] = [
    strand(true, 66.0, 22.0, 137.0, true),
    strand(true, 66.0, 183.0, 218.0, false),
    strand(true, 146.0, 22.0, 57.0, true),
    strand(true, 146.0, 103.0, 218.0, false),
    strand(false, 66.0, 22.0, 57.0, true),
    strand(false, 66.0, 103.0, 218.0, false),
    strand(false, 146.0, 22.0, 137.0, true),
    strand(false, 146.0, 183.0, 218.0, false),
];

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
        if waiting.get() && closed.get().is_none() && elapsed >= MIN_SHOW {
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
    let manager = adw::StyleManager::default();
    if manager.system_supports_color_schemes() && !manager.is_dark() {
        Appearance::Light
    } else {
        Appearance::Dark
    }
}

fn source(cr: &cairo::Context, color: Rgba, alpha: f64) {
    let alpha = f64::from(color.a) * alpha;
    cr.set_source_rgba(color.r.into(), color.g.into(), color.b.into(), alpha);
}

fn capsule(cr: &cairo::Context, (x, y, width, height): (f64, f64, f64, f64)) {
    let radius = (width.min(height) / 2.0).max(0.0);
    cr.new_sub_path();
    cr.arc(x + width - radius, y + radius, radius, -TAU / 4.0, 0.0);
    cr.arc(
        x + width - radius,
        y + height - radius,
        radius,
        0.0,
        TAU / 4.0,
    );
    cr.arc(
        x + radius,
        y + height - radius,
        radius,
        TAU / 4.0,
        TAU / 2.0,
    );
    cr.arc(x + radius, y + radius, radius, TAU / 2.0, TAU * 0.75);
    cr.close_path();
}

fn paint(cr: &cairo::Context, (width, height): (f64, f64), theme: &Theme, frame: Frame) {
    let ring = 2.0 * (RING_RADIUS + DOT_RADIUS);
    let total = LOGO + LOGO_GAP + ring + BAR_GAP + BAR_HEIGHT;
    let center = width / 2.0;
    let mut y = ((height - total) / 2.0 + f64::from(frame.look.shift)).round();
    let alpha = f64::from(frame.look.content);
    draw_logo(cr, (center - LOGO / 2.0).round(), y, alpha);
    y += LOGO + LOGO_GAP + ring / 2.0;
    let spin = f64::from(frame.elapsed);
    draw_ring(cr, (center, y), theme.accent, spin, alpha);
    y += ring / 2.0 + BAR_GAP;
    let track = (
        (center - BAR_WIDTH / 2.0).round(),
        y.round(),
        BAR_WIDTH,
        BAR_HEIGHT,
    );
    draw_bar(cr, track, theme, spin, alpha);
}

fn draw_logo(cr: &cairo::Context, x: f64, y: f64, alpha: f64) {
    let unit = LOGO / VIEW;
    let cap = THREAD / 2.0;
    for strand in &STRANDS {
        let color = if strand.vertical { WARP } else { WEFT };
        let (start, end) = if strand.round_start {
            (strand.from, strand.to + cap)
        } else {
            (strand.from - cap, strand.to)
        };
        let place = |from: f64, to: f64| {
            let length = to - from;
            let (px, py, w, h) = match strand.vertical {
                true => (strand.across, from, THREAD, length),
                false => (from, strand.across, length, THREAD),
            };
            (x + px * unit, y + py * unit, w * unit, h * unit)
        };
        let (cx, cy, cw, ch) = place(strand.from, strand.to);
        cr.save().ok();
        cr.rectangle(cx, cy, cw, ch);
        cr.clip();
        capsule(cr, place(start, end));
        source(cr, color, alpha);
        cr.fill().ok();
        cr.restore().ok();
    }
}

fn draw_ring(cr: &cairo::Context, (cx, cy): (f64, f64), color: Rgba, spin: f64, alpha: f64) {
    let head = (spin / TURN_SECONDS).rem_euclid(1.0) * TAU;
    for index in 0..DOTS {
        let behind = index as f64 / DOTS as f64;
        let angle = head - behind * TAU;
        let faded = 1.0 - behind * (1.0 - FAINTEST_DOT);
        cr.new_path();
        cr.arc(
            cx + RING_RADIUS * angle.cos(),
            cy + RING_RADIUS * angle.sin(),
            DOT_RADIUS,
            0.0,
            TAU,
        );
        source(cr, color, alpha * faded);
        cr.fill().ok();
    }
}

fn draw_bar(
    cr: &cairo::Context,
    track: (f64, f64, f64, f64),
    theme: &Theme,
    spin: f64,
    alpha: f64,
) {
    let (x, y, width, height) = track;
    capsule(cr, track);
    source(cr, theme.text_muted, alpha * TRACK_ALPHA);
    cr.fill().ok();
    let sweep = (spin / SWEEP_SECONDS).rem_euclid(1.0);
    let start = sweep * (1.0 + SWEEP_SHARE) - SWEEP_SHARE;
    cr.save().ok();
    capsule(cr, track);
    cr.clip();
    capsule(cr, (x + start * width, y, SWEEP_SHARE * width, height));
    source(cr, theme.accent, alpha);
    cr.fill().ok();
    cr.restore().ok();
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

    #[test]
    fn strands_stay_inside_the_view() {
        for strand in &STRANDS {
            assert!(strand.from >= 0.0 && strand.to <= VIEW);
            assert!(strand.across + THREAD <= VIEW);
        }
    }
}
