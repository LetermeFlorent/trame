use gtk::cairo;
use trame::theme::Rgba;

use super::{LOGO, capsule, source};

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

pub(super) fn draw_logo(cr: &cairo::Context, x: f64, y: f64, alpha: f64) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strands_stay_inside_the_view() {
        for strand in &STRANDS {
            assert!(strand.from >= 0.0 && strand.to <= VIEW);
            assert!(strand.across + THREAD <= VIEW);
        }
    }
}
