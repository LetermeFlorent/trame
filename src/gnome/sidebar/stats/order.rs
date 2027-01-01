use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, graphene};
use trame::host::system::Stat;

use super::Stats;
use crate::gnome::prefs;
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::commit;

const ABOVE_CLASS: &str = "trame-drop-above";
const BELOW_CLASS: &str = "trame-drop-below";
const PAGE: &str = "system";

impl Stats {
    fn line_at(&self, y: f64) -> Option<(usize, bool)> {
        let lines = self.lines.borrow();
        let shown = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.widget.is_mapped());
        let mut last = None;
        for (index, line) in shown {
            let bounds = line.widget.compute_bounds(&self.widget)?;
            let (top, tall) = (f64::from(bounds.y()), f64::from(bounds.height()));
            if y < top + tall {
                return Some((index, y >= top + tall / 2.0));
            }
            last = Some((index, true));
        }
        last
    }

    fn spot(&self, y: f64) -> Option<(usize, bool)> {
        let spot = self.line_at(y)?;
        let stats: Vec<Stat> = self.lines.borrow().iter().map(|line| line.stat).collect();
        Some(around_kind(&stats, spot))
    }

    fn spot_from(&self, target: &gtk::DropTarget, y: f64) -> Option<(usize, bool)> {
        let dropped = graphene::Point::new(0.0, y as f32);
        let inside = target.widget()?.compute_point(&self.widget, &dropped)?;
        self.spot(inside.y().into())
    }

    fn stat_at(&self, target: &gtk::DropTarget, y: f64) -> Option<(Stat, bool)> {
        let (index, below) = self.spot_from(target, y)?;
        Some((self.lines.borrow()[index].stat, below))
    }

    fn mark(&self, spot: Option<(usize, bool)>) {
        for (index, line) in self.lines.borrow().iter().enumerate() {
            for (class, below) in [(ABOVE_CLASS, false), (BELOW_CLASS, true)] {
                match spot == Some((index, below)) {
                    true => line.widget.add_css_class(class),
                    false => line.widget.remove_css_class(class),
                }
            }
        }
    }
}

pub fn around_kind(stats: &[Stat], (index, below): (usize, bool)) -> (usize, bool) {
    let same = |other: &&Stat| **other == stats[index];
    let before = stats[..index].iter().rev().take_while(same).count();
    let after = stats[index..].iter().take_while(same).count();
    let halves = before * 2 + usize::from(below);
    match halves < before + after {
        true => (index - before, false),
        false => (index + after - 1, true),
    }
}

pub fn wire_stats(ctx: &Rc<WindowCtx>) {
    let panel = &ctx.shell.sidebar.stats.widget;
    panel.add_controller(drag_source(ctx));
    ctx.shell.sidebar.view.add_controller(drop_target(ctx));
    let click = gtk::GestureClick::new();
    let weak = Rc::downgrade(ctx);
    click.connect_released(move |_, presses, _, _| {
        if let Some(ctx) = weak.upgrade().filter(|_| presses == 1) {
            prefs::open(&ctx, Some(PAGE.into()));
        }
    });
    panel.add_controller(click);
}

fn drag_source(ctx: &Rc<WindowCtx>) -> gtk::DragSource {
    let source = gtk::DragSource::builder()
        .actions(gdk::DragAction::MOVE)
        .build();
    let weak = Rc::downgrade(ctx);
    source.connect_prepare(move |source, _, y| {
        let ctx = weak.upgrade()?;
        let stats = &ctx.shell.sidebar.stats;
        let (index, _) = stats.line_at(y)?;
        let lines = stats.lines.borrow();
        let line = &lines[index];
        source.set_icon(Some(&gtk::WidgetPaintable::new(Some(&line.widget))), 0, 0);
        Some(gdk::ContentProvider::for_value(
            &(line.stat as i32).to_value(),
        ))
    });
    source
}

fn drop_target(ctx: &Rc<WindowCtx>) -> gtk::DropTarget {
    let target = gtk::DropTarget::new(i32::static_type(), gdk::DragAction::MOVE);
    let weak = Rc::downgrade(ctx);
    target.connect_motion(move |target, _, y| {
        if let Some(ctx) = weak.upgrade() {
            let stats = &ctx.shell.sidebar.stats;
            stats.mark(stats.spot_from(target, y));
        }
        gdk::DragAction::MOVE
    });
    let weak = Rc::downgrade(ctx);
    target.connect_leave(move |_| {
        if let Some(ctx) = weak.upgrade() {
            ctx.shell.sidebar.stats.mark(None);
        }
    });
    let weak = Rc::downgrade(ctx);
    target.connect_drop(move |target, value, _, y| {
        let index = value
            .get::<i32>()
            .ok()
            .and_then(|i| usize::try_from(i).ok());
        let carried = index.and_then(|index| Stat::ALL.get(index).copied());
        let (Some(ctx), Some(stat)) = (weak.upgrade(), carried) else {
            return false;
        };
        let stats = &ctx.shell.sidebar.stats;
        stats.mark(None);
        let Some((beside, below)) = stats.stat_at(target, y) else {
            return false;
        };
        commit(&ctx, |s| {
            let next = |p: &mut trame::preferences::Preferences| p.stats.carry(stat, beside, below);
            s.set_preferences(s.desk.preferences.with(next));
        });
        true
    });
    target
}
