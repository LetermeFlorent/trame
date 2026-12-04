use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};

use super::carry::CARRIED;
use super::lone::torn_out;
use crate::gnome::window::WindowCtx;

thread_local! {
    static OVER: Cell<bool> = const { Cell::new(false) };
    static HOOKED: RefCell<Option<glib::WeakRef<gdk::Drag>>> = const { RefCell::new(None) };
}

pub fn dropped_outside(reason: gdk::DragCancelReason) -> bool {
    outside(reason, OVER.get())
}

fn outside(reason: gdk::DragCancelReason, over: bool) -> bool {
    match reason {
        gdk::DragCancelReason::NoTarget => true,
        gdk::DragCancelReason::Error => !over,
        _ => false,
    }
}

pub fn watch_outside(ctx: &Rc<WindowCtx>) {
    let motion = gtk::DropControllerMotion::new();
    let weak = Rc::downgrade(ctx);
    motion.connect_enter(move |motion, _, _| {
        OVER.set(true);
        let drag = motion.drop().and_then(|drop| drop.drag());
        if let (Some(c), Some(drag)) = (weak.upgrade(), drag) {
            hook_tab_drag(&c, &drag);
        }
    });
    motion.connect_leave(|_| OVER.set(false));
    ctx.window.add_controller(motion);
}

fn hook_tab_drag(ctx: &Rc<WindowCtx>, drag: &gdk::Drag) {
    let known = HOOKED.with_borrow(|h| h.as_ref().and_then(glib::WeakRef::upgrade));
    let page = adw::TabPage::static_type();
    if known.as_ref() == Some(drag) || !drag.formats().contains_type(page) {
        return;
    }
    let Some((_, id)) = CARRIED.get().filter(|(key, _)| *key == ctx.key) else {
        return;
    };
    HOOKED.replace(Some(drag.downgrade()));
    let weak = Rc::downgrade(ctx);
    drag.connect_cancel(move |_, reason| {
        let missed = reason == gdk::DragCancelReason::Error && dropped_outside(reason);
        if let Some(c) = weak.upgrade().filter(|_| missed) {
            glib::idle_add_local_once(move || torn_out(&c, id));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_drop_counts_as_outside_only_away_from_every_window() {
        use gdk::DragCancelReason::{Error, NoTarget, UserCancelled};
        assert!(outside(Error, false));
        assert!(!outside(Error, true));
        assert!(outside(NoTarget, true));
        assert!(!outside(UserCancelled, false));
    }
}
