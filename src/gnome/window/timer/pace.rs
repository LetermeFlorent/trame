use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::glib;
use trame::session::SessionId;

use super::follow;
use crate::gnome::sidebar::weave::STEP;
use crate::gnome::state::WindowState;
use crate::gnome::window::WindowCtx;

const MIN_WAIT: Duration = Duration::from_millis(4);
const WATCHED_FRAME: Duration = Duration::from_millis(16);
const HIDDEN_FRAME: Duration = Duration::from_millis(200);

pub struct Wake {
    at: Instant,
    source: glib::SourceId,
}

#[derive(Debug, PartialEq, Eq)]
enum Draw {
    Now,
    Planned,
    At(Instant),
}

pub fn follow_output(ctx: &Rc<WindowCtx>, id: SessionId) {
    let frame = frame_of(&ctx.state.borrow(), id);
    let planned = ctx.wake.borrow().as_ref().map(|wake| wake.at);
    match next_draw(ctx.updated.get(), Instant::now(), frame, planned) {
        Draw::Now => follow(ctx),
        Draw::Planned => {}
        Draw::At(at) => wake_at(ctx, at),
    }
}

pub fn follow_early(ctx: &Rc<WindowCtx>) {
    let soon = Instant::now() + STEP;
    if ctx
        .wake
        .borrow()
        .as_ref()
        .is_some_and(|wake| wake.at <= soon)
    {
        follow(ctx);
    }
}

pub fn schedule_wake(ctx: &Rc<WindowCtx>) {
    let next = ctx.state.borrow_mut().about_to_wait(ctx.updated.get());
    match next {
        Some(at) => wake_at(ctx, at.max(Instant::now() + MIN_WAIT)),
        None => stop_wake(ctx),
    }
}

fn frame_of(state: &WindowState, id: SessionId) -> Duration {
    let watched = state.desk.workspace.active_tab() == Some(id);
    match (state.hidden, watched) {
        (true, _) => HIDDEN_FRAME,
        (false, true) => WATCHED_FRAME,
        (false, false) => STEP,
    }
}

fn next_draw(updated: Instant, now: Instant, frame: Duration, planned: Option<Instant>) -> Draw {
    let due = updated + frame;
    if due <= now {
        return Draw::Now;
    }
    match planned {
        Some(at) if at <= due => Draw::Planned,
        _ => Draw::At(due),
    }
}

fn whole_ms(wait: Duration) -> Duration {
    Duration::from_millis(wait.as_nanos().div_ceil(1_000_000) as u64)
}

fn stop_wake(ctx: &WindowCtx) {
    if let Some(old) = ctx.wake.borrow_mut().take() {
        old.source.remove();
    }
}

fn wake_at(ctx: &Rc<WindowCtx>, at: Instant) {
    stop_wake(ctx);
    let weak = Rc::downgrade(ctx);
    let left = at.saturating_duration_since(Instant::now());
    let source = glib::timeout_add_local_once(whole_ms(left), move || {
        if let Some(ctx) = weak.upgrade() {
            ctx.wake.take();
            follow(&ctx);
        }
    });
    ctx.wake.replace(Some(Wake { at, source }));
}

#[cfg(test)]
mod tests;
