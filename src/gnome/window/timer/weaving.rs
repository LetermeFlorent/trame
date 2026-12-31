use std::rc::Rc;
use std::time::Instant;

use gtk::glib;

use super::pace::follow_early;
use crate::gnome::sidebar::weave::{STEP, step_at};
use crate::gnome::window::WindowCtx;

pub fn follow(ctx: &Rc<WindowCtx>) {
    let wanted = !ctx.state.borrow().hidden
        && (ctx.shell.sidebar.is_weaving() || ctx.panes.borrow().is_weaving());
    let mut timer = ctx.weaving.borrow_mut();
    if wanted == timer.is_some() {
        return;
    }
    match timer.take() {
        Some(running) => running.remove(),
        None => *timer = Some(start(ctx)),
    }
}

fn start(ctx: &Rc<WindowCtx>) -> glib::SourceId {
    let weak = Rc::downgrade(ctx);
    let since = Instant::now();
    glib::timeout_add_local(STEP, move || {
        let Some(ctx) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        follow_early(&ctx);
        let step = step_at(since.elapsed());
        ctx.shell.sidebar.weave(step);
        ctx.panes.borrow().weave(step);
        glib::ControlFlow::Continue
    })
}
