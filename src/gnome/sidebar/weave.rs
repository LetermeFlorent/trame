use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{cairo, gdk, glib};

pub const WEAVE_PERIOD: f32 = 2.4;
const VIEW: f64 = 240.0;
const THREAD: f64 = 28.0;
const START: f64 = 22.0;
const END: f64 = 218.0;
const GHOST: f64 = 0.28;
const STAGGER: f64 = 0.07;
const SWEEP: f64 = 0.26;
const RELEASE: f64 = 0.5;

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

pub struct Slot {
    stack: gtk::Stack,
    area: gtk::DrawingArea,
    phase: Rc<Cell<f32>>,
}

impl Slot {
    pub fn new(icon: &impl IsA<gtk::Widget>, size: i32) -> Self {
        let phase = Rc::new(Cell::new(0.0));
        let area = gtk::DrawingArea::builder()
            .content_width(size)
            .content_height(size)
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .build();
        let shown = phase.clone();
        area.set_draw_func(move |area, cr, width, height| {
            let side = f64::from(width.min(height));
            let _ = draw_weaving(cr, side, ink(&area.color()), f64::from(shown.get()));
        });
        let stack = gtk::Stack::new();
        stack.add_named(icon, Some("icon"));
        stack.add_named(&area, Some("weave"));
        Self { stack, area, phase }
    }

    pub fn widget(&self) -> &gtk::Stack {
        &self.stack
    }

    pub fn update(&self, working: bool, phase: f32) {
        let name = if working { "weave" } else { "icon" };
        if self.stack.visible_child_name().as_deref() != Some(name) {
            self.stack.set_visible_child_name(name);
        }
        if working && self.phase.replace(phase) != phase {
            self.area.queue_draw();
        }
    }
}

type Ink = (f64, f64, f64, f64);

fn ink(color: &gdk::RGBA) -> Ink {
    let channel = |value: f32| f64::from(value);
    (
        channel(color.red()),
        channel(color.green()),
        channel(color.blue()),
        channel(color.alpha()),
    )
}

pub fn texture(side: i32, color: &gdk::RGBA, phase: f32) -> Option<gdk::MemoryTexture> {
    let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, side, side).ok()?;
    let cr = cairo::Context::new(&surface).ok()?;
    draw_weaving(&cr, f64::from(side), ink(color), f64::from(phase)).ok()?;
    drop(cr);
    let stride = surface.stride() as usize;
    let data = surface.take_data().ok()?;
    let bytes = glib::Bytes::from(&data[..]);
    Some(gdk::MemoryTexture::new(
        side,
        side,
        gdk::MemoryFormat::B8g8r8a8Premultiplied,
        &bytes,
        stride,
    ))
}

fn draw_weaving(cr: &cairo::Context, side: f64, ink: Ink, phase: f64) -> Result<(), cairo::Error> {
    let unit = side / VIEW;
    cr.scale(unit, unit);
    let (r, g, b, a) = ink;
    for strand in &STRANDS {
        cr.set_source_rgba(r, g, b, a * GHOST);
        draw_strand(cr, strand, (strand.from, strand.to))?;
        let delay = turn(strand) * STAGGER;
        let from = strand.from.max(reach(phase - RELEASE - delay));
        let to = strand.to.min(reach(phase - delay));
        if to > from {
            cr.set_source_rgba(r, g, b, a);
            draw_strand(cr, strand, (from, to))?;
        }
    }
    Ok(())
}

fn turn(strand: &Strand) -> f64 {
    let second = if strand.across > VIEW / 2.0 { 2.0 } else { 0.0 };
    second + if strand.vertical { 0.0 } else { 1.0 }
}

fn reach(time: f64) -> f64 {
    let t = (time / SWEEP).clamp(0.0, 1.0);
    START + (END - START) * t * t * (3.0 - 2.0 * t)
}

fn draw_strand(cr: &cairo::Context, strand: &Strand, span: (f64, f64)) -> Result<(), cairo::Error> {
    let place = |along: f64, length: f64| match strand.vertical {
        true => (strand.across, along, THREAD, length),
        false => (along, strand.across, length, THREAD),
    };
    let (from, to) = span;
    let cap = THREAD / 2.0;
    let (start, end) = match strand.round_start {
        true if to >= strand.to => (from, to + cap),
        false if from <= strand.from => (from - cap, to),
        _ => (from, to),
    };
    cr.save()?;
    let (x, y, w, h) = place(from, to - from);
    cr.rectangle(x, y, w, h);
    cr.clip();
    let (x, y, w, h) = place(start, end - start);
    rounded(cr, (x, y, w, h), cap);
    cr.fill()?;
    cr.restore()
}

fn rounded(cr: &cairo::Context, rect: (f64, f64, f64, f64), radius: f64) {
    let (x, y, w, h) = rect;
    let r = radius.min(w / 2.0).min(h / 2.0);
    let quarter = std::f64::consts::FRAC_PI_2;
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -quarter, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, quarter);
    cr.arc(x + r, y + h - r, r, quarter, 2.0 * quarter);
    cr.arc(x + r, y + r, r, 2.0 * quarter, 3.0 * quarter);
    cr.close_path();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_is_square_and_inked() {
        let texture = texture(16, &gdk::RGBA::new(1.0, 1.0, 1.0, 1.0), 0.1).unwrap();
        assert_eq!((texture.width(), texture.height()), (16, 16));
        let mut pixels = vec![0u8; 16 * 16 * 4];
        texture.download(&mut pixels, 16 * 4);
        assert!(pixels.chunks(4).any(|pixel| pixel[3] > 0));
    }

    #[test]
    fn sweep_runs_from_start_to_end() {
        assert_eq!(reach(-1.0), START);
        assert_eq!(reach(SWEEP), END);
        assert!((reach(SWEEP / 2.0) - (START + END) / 2.0).abs() < 1e-9);
    }

    #[test]
    fn strands_turn_in_four_steps() {
        let turns: Vec<f64> = STRANDS.iter().map(turn).collect();
        assert!(turns.iter().all(|t| (0.0..4.0).contains(t)));
        assert_eq!(turns.iter().cloned().fold(0.0, f64::max), 3.0);
    }
}
