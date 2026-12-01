use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::{gdk, glib};
use trame::workspace::Node;

use super::flexes::set_share;
use crate::gnome::window::WindowCtx;

type Held = (
    glib::WeakRef<gtk::Paned>,
    glib::WeakRef<gtk::GestureDrag>,
    i32,
);

thread_local! {
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

struct Handle {
    share: Cell<f32>,
    applied: Cell<Option<i32>>,
    ctx: Weak<WindowCtx>,
    divider: Divider,
}

pub struct Divider {
    pub path: Vec<usize>,
    pub index: usize,
}

impl Handle {
    fn position(&self, paned: &gtk::Paned) -> i32 {
        (extent(paned) as f32 * self.share.get()).round() as i32
    }
}

pub fn track(ctx: &Rc<WindowCtx>, paned: &gtk::Paned, share: f32, divider: Divider) {
    let handle = Rc::new(Handle {
        share: Cell::new(share),
        applied: Cell::new(None),
        ctx: Rc::downgrade(ctx),
        divider,
    });
    keep_share(paned, handle.clone());
    write_back(paned, handle);
    watch_hold(paned);
}

pub fn wire_escape(ctx: &Rc<WindowCtx>) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(|_, key, _, _| {
        if key != gdk::Key::Escape {
            return glib::Propagation::Proceed;
        }
        let Some((paned, gesture, start)) = HELD.take() else {
            return glib::Propagation::Proceed;
        };
        if let Some(gesture) = gesture.upgrade() {
            gesture.reset();
        }
        if let Some(paned) = paned.upgrade() {
            paned.set_position(start);
        }
        glib::Propagation::Stop
    });
    ctx.window.add_controller(keys);
}

fn watch_hold(paned: &gtk::Paned) {
    let controllers = paned.observe_controllers();
    let drags = controllers.iter::<glib::Object>().flatten();
    for gesture in drags.filter_map(|c| c.downcast::<gtk::GestureDrag>().ok()) {
        let start = Rc::new(Cell::new(paned.position()));
        let (weak, begun) = (paned.downgrade(), Rc::clone(&start));
        gesture.connect_drag_begin(move |_, _, _| {
            if let Some(paned) = weak.upgrade() {
                begun.set(paned.position());
            }
        });
        let weak = paned.downgrade();
        gesture.connect_drag_update(move |gesture, _, _| {
            HELD.set(Some((weak.clone(), gesture.downgrade(), start.get())));
        });
        gesture.connect_drag_end(|_, _, _| HELD.set(None));
    }
}

fn extent(paned: &gtk::Paned) -> i32 {
    match paned.orientation() {
        gtk::Orientation::Horizontal => paned.width(),
        _ => paned.height(),
    }
}

fn keep_share(paned: &gtk::Paned, handle: Rc<Handle>) {
    paned.connect_max_position_notify(move |paned| {
        let weak = paned.downgrade();
        let handle = handle.clone();
        glib::idle_add_local_once(move || {
            if let Some(paned) = weak.upgrade() {
                handle.applied.set(Some(paned.max_position()));
                paned.set_position(handle.position(&paned));
            }
        });
    });
}

fn write_back(paned: &gtk::Paned, handle: Rc<Handle>) {
    paned.connect_position_notify(move |paned| {
        let size = extent(paned);
        let moved = paned.position() != handle.position(paned);
        if Some(paned.max_position()) != handle.applied.get() || size <= 0 || !moved {
            return;
        }
        handle.share.set(paned.position() as f32 / size as f32);
        let Some(c) = handle.ctx.upgrade().filter(|c| !c.shell.syncing.get()) else {
            return;
        };
        let Ok(mut s) = c.state.try_borrow_mut() else {
            return;
        };
        let inst = s.desk.workspace.active_instance_mut();
        if let Some(Node::Split { flexes, pinned, .. }) =
            inst.and_then(|inst| inst.root.node_mut(&handle.divider.path))
        {
            set_share(flexes, pinned, handle.divider.index, handle.share.get());
            s.relayout();
        }
    });
}
