mod gauge;
mod line;
mod order;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::glib;
use trame::host::system::{Piece, Reader, Reading, Shown, Stat};
use trame::locale::Strings;
use trame::ui::SidebarMode;

use crate::gnome::window::WindowCtx;
use line::Line;
pub use order::wire_stats;

const EVERY_SECONDS: u32 = 2;
const FIRST_LOOK: Duration = Duration::from_millis(500);
const PANEL_CLASS: &str = "trame-stats";

pub struct Stats {
    pub widget: gtk::Box,
    lines: RefCell<Vec<Line>>,
    shown: RefCell<Shown>,
    strings: Cell<Option<&'static Strings>>,
    reader: RefCell<Reader>,
    timer: RefCell<Option<glib::SourceId>>,
}

impl Stats {
    pub fn new() -> Self {
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
        widget.add_css_class(PANEL_CLASS);
        widget.set_visible(false);
        Self {
            widget,
            lines: RefCell::default(),
            shown: RefCell::new(Shown::of([])),
            strings: Cell::new(None),
            reader: RefCell::new(Reader::new(Path::new("/"))),
            timer: RefCell::new(None),
        }
    }

    fn arrange(&self, shown: &Shown, strings: &'static Strings) -> bool {
        let same_words = self.strings.get().is_some_and(|s| std::ptr::eq(s, strings));
        if same_words && *self.shown.borrow() == *shown {
            return false;
        }
        self.strings.set(Some(strings));
        self.shown.replace(shown.clone());
        self.lay(shown.list().iter().map(|&stat| (stat, None)), strings);
        true
    }

    fn lay<'a>(&self, figures: impl Iterator<Item = (Stat, Option<&'a Piece>)>, strings: &Strings) {
        let mut lines = self.lines.borrow_mut();
        for line in lines.drain(..) {
            self.widget.remove(&line.widget);
        }
        for (stat, piece) in figures {
            let line = Line::new(stat, piece, strings.stats.names[stat as usize]);
            self.widget.append(&line.widget);
            lines.push(line);
        }
    }

    fn fill(&self, readings: &[Reading], strings: &Strings) {
        let pairs = |lines: &[Line]| {
            let mut pairs = lines.iter().zip(readings);
            lines.len() == readings.len() && pairs.all(|(line, reading)| line.holds(reading))
        };
        if !pairs(&self.lines.borrow()) {
            let figures = readings.iter();
            self.lay(figures.map(|r| (r.stat, r.piece.as_ref())), strings);
        }
        for (line, reading) in self.lines.borrow().iter().zip(readings) {
            line.show(reading);
        }
    }

    fn look(&self) {
        let Some(strings) = self.strings.get().filter(|_| self.widget.is_mapped()) else {
            return;
        };
        let shown = self.shown.borrow();
        let mut reader = self.reader.borrow_mut();
        let readings = reader.read(shown.list(), &strings.stats.words, Instant::now());
        self.fill(&readings, strings);
    }
}

pub fn follow(ctx: &Rc<WindowCtx>) {
    let stats = &ctx.shell.sidebar.stats;
    let (changed, wanted) = {
        let s = ctx.state.borrow();
        let shown = &s.desk.preferences.stats;
        let changed = stats.arrange(shown, s.desk.strings);
        let open = s.desk.workspace.sidebar == SidebarMode::Open;
        let filled = open && !shown.list().is_empty();
        if stats.widget.get_visible() != filled {
            stats.widget.set_visible(filled);
        }
        (changed, filled && !s.hidden)
    };
    let mut timer = stats.timer.borrow_mut();
    if wanted != timer.is_some() {
        match timer.take() {
            Some(running) => running.remove(),
            None => *timer = Some(start(ctx)),
        }
    }
    if wanted && changed {
        look_soon(ctx);
    }
}

fn start(ctx: &Rc<WindowCtx>) -> glib::SourceId {
    let weak = Rc::downgrade(ctx);
    glib::timeout_add_seconds_local(EVERY_SECONDS, move || match weak.upgrade() {
        Some(ctx) => {
            ctx.shell.sidebar.stats.look();
            glib::ControlFlow::Continue
        }
        None => glib::ControlFlow::Break,
    })
}

fn look_soon(ctx: &Rc<WindowCtx>) {
    for wait in [Duration::ZERO, FIRST_LOOK] {
        let weak = Rc::downgrade(ctx);
        glib::timeout_add_local_once(wait, move || {
            if let Some(ctx) = weak.upgrade() {
                ctx.shell.sidebar.stats.look();
            }
        });
    }
}
