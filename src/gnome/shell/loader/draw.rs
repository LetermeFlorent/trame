mod logo;

use std::f64::consts::TAU;

use gtk::cairo;
use trame::theme::{Rgba, Theme};

use super::Frame;
use logo::draw_logo;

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

pub(super) fn paint(cr: &cairo::Context, (width, height): (f64, f64), theme: &Theme, frame: Frame) {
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
