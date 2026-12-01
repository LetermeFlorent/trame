use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::glib;
use trame::session::SessionEvent;

use super::WindowCtx;
use super::actions::configure_pane;
use super::input::raise_if_asked;
use crate::gnome::dialogs::confirm;
use crate::gnome::prefs::density;
use crate::gnome::state::WindowState;

const MIN_WAKE_WAIT: Duration = Duration::from_millis(4);
const FRAME_TOLERANCE: f32 = 0.5;
const SCALE_TOLERANCE: f32 = 0.01;

pub fn refresh(ctx: &Rc<WindowCtx>) {
    update(ctx, true);
}

pub static DBG: [std::sync::atomic::AtomicU64; 8] = [const { std::sync::atomic::AtomicU64::new(0) }; 8];
pub fn dbg_add(i: usize, t: Instant) {
    DBG[i].fetch_add(t.elapsed().as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
    DBG[i + 4].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}
fn update(ctx: &Rc<WindowCtx>, redraw: bool) {
    let t0 = Instant::now();
    sync_geometry(ctx);
    raise_if_asked(ctx);
    let t1 = Instant::now();
    sync_panes_and_chrome(ctx, redraw);
    dbg_add(1, t1);
    confirm::sync(ctx);
    let t2 = Instant::now();
    schedule_wake(ctx);
    dbg_add(2, t2);
    dbg_add(0, t0);
    if DBG[4].load(std::sync::atomic::Ordering::Relaxed) % 300 == 0 {
        let v: Vec<u64> = DBG.iter().map(|a| a.load(std::sync::atomic::Ordering::Relaxed)).collect();
        eprintln!("DBG update us/n {}/{} panes+chrome {} wake {} paint {}/{}", v[0], v[4], v[1], v[2], v[3], v[7]);
    }
}

pub fn commit(ctx: &Rc<WindowCtx>, change: impl FnOnce(&mut WindowState)) {
    change(&mut ctx.state.borrow_mut());
    refresh(ctx);
    settle_now(ctx);
}

pub fn relayout(ctx: &Rc<WindowCtx>, change: impl FnOnce(&mut WindowState)) {
    {
        let mut s = ctx.state.borrow_mut();
        change(&mut s);
        s.relayout();
    }
    refresh(ctx);
}

pub fn settle_now(ctx: &Rc<WindowCtx>) {
    if let Some(fleet) = ctx.fleet.upgrade() {
        fleet.borrow_mut().settle(&ctx.app, Some(ctx.key));
    }
}

pub fn on_session_event(ctx: &Rc<WindowCtx>, event: SessionEvent) {
    let exiting = ctx.exiting();
    let output_id = ctx.state.borrow_mut().session_event(exiting, event);
    if let Some(id) = output_id {
        let s = ctx.state.borrow();
        let display = gtk::prelude::WidgetExt::display(&ctx.window);
        ctx.notices
            .borrow_mut()
            .forward(&s, id, Some(&ctx.app), Some(&display));
    }
    update(ctx, false);
    settle_now(ctx);
}

fn sync_geometry(ctx: &WindowCtx) {
    let scale = ctx.window.scale_factor().max(1) as f32;
    let physical = |w: &gtk::Widget| {
        let (w, h) = (w.width().max(1), w.height().max(1));
        (w as f32 * scale, h as f32 * scale)
    };
    let window = match ctx.window.default_size() {
        (w, h) if w > 0 && h > 0 => (w as f32 * scale, h as f32 * scale),
        _ => physical(ctx.window.upcast_ref()),
    };
    let frame = match ctx.stack.width() {
        0 => window,
        _ => physical(ctx.stack.upcast_ref()),
    };
    let mut s = ctx.state.borrow_mut();
    s.window_size = window;
    if (s.window_scale - scale).abs() > SCALE_TOLERANCE {
        s.window_scale = scale;
        s.frame_size = frame;
        s.apply_scale();
    } else if (s.frame_size.0 - frame.0).abs() > FRAME_TOLERANCE
        || (s.frame_size.1 - frame.1).abs() > FRAME_TOLERANCE
    {
        s.frame_size = frame;
        s.relayout();
    }
}

fn sync_panes_and_chrome(ctx: &Rc<WindowCtx>, redraw: bool) {
    ctx.shell.syncing.set(true);
    let tp = Instant::now();
    ctx.panes.borrow_mut().sync(ctx, redraw, &mut |id, view| {
        configure_pane(ctx, id, view);
    });
    if DBG[4].load(std::sync::atomic::Ordering::Relaxed) % 300 == 0 { eprintln!("DBG panes {}us", tp.elapsed().as_micros()); }
    ctx.shell.syncing.set(false);
    let s = ctx.state.borrow();
    ctx.panes.borrow().sync_modals(&s, &ctx.picture);
    ctx.picture.apply_theme(&s.desk.theme);
    density::apply(s.desk.preferences.density);
    ctx.shell.notices.set_progress(&s.update, s.desk.strings);
    ctx.shell.sync(&ctx.window, &s);
}

fn schedule_wake(ctx: &Rc<WindowCtx>) {
    if let Some(old) = ctx.timer.borrow_mut().take() {
        old.remove();
    }
    let now = Instant::now();
    let next = ctx.state.borrow_mut().about_to_wait(now);
    let Some(at) = next else { return };
    let wait = at.saturating_duration_since(now).max(MIN_WAKE_WAIT);
    let weak = Rc::downgrade(ctx);
    let id = glib::timeout_add_local_once(wait, move || {
        if let Some(c) = weak.upgrade() {
            *c.timer.borrow_mut() = None;
            update(&c, false);
            settle_now(&c);
        }
    });
    *ctx.timer.borrow_mut() = Some(id);
}
