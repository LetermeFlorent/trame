use std::collections::HashMap;
use std::rc::Rc;

use adw::prelude::*;
use trame::workspace::{Axis, Node, PaneId};

use super::handle::{Divider, track};
use crate::gnome::tabs::Leaf;
use crate::gnome::window::WindowCtx;

const EVEN_FLEX: f32 = 1.0;

struct Split<'a> {
    axis: Axis,
    children: &'a [Node],
    flexes: &'a [f32],
    path: Vec<usize>,
}

pub fn build(
    ctx: &Rc<WindowCtx>,
    node: &Node,
    path: Vec<usize>,
    leaves: &HashMap<PaneId, Leaf>,
) -> gtk::Widget {
    match node {
        Node::Pane(id) => match leaves.get(id) {
            Some(leaf) => {
                let widget = leaf.widget.clone().upcast();
                detach(&widget);
                widget
            }
            None => gtk::Box::new(gtk::Orientation::Vertical, 0).upcast(),
        },
        Node::Split {
            axis,
            children,
            flexes,
            ..
        } => {
            let split = Split {
                axis: *axis,
                children,
                flexes,
                path,
            };
            chain(ctx, &split, 0, leaves)
        }
    }
}

fn chain(
    ctx: &Rc<WindowCtx>,
    split: &Split,
    index: usize,
    leaves: &HashMap<PaneId, Leaf>,
) -> gtk::Widget {
    let Some(head) = split.children.get(index) else {
        return gtk::Box::new(gtk::Orientation::Vertical, 0).upcast();
    };
    let start = build(ctx, head, [&split.path[..], &[index]].concat(), leaves);
    if index + 1 >= split.children.len() {
        return start;
    }
    let end = chain(ctx, split, index + 1, leaves);
    let orientation = match split.axis {
        Axis::Row => gtk::Orientation::Horizontal,
        Axis::Column => gtk::Orientation::Vertical,
    };
    let paned = gtk::Paned::builder()
        .orientation(orientation)
        .start_child(&start)
        .end_child(&end)
        .shrink_start_child(false)
        .shrink_end_child(false)
        .wide_handle(false)
        .build();
    let flex = |at: usize| split.flexes.get(at).copied().unwrap_or(EVEN_FLEX);
    let total: f32 = (index..split.children.len()).map(flex).sum();
    let share = flex(index) / total.max(f32::EPSILON);
    let path = split.path.clone();
    track(ctx, &paned, share, Divider { path, index });
    paned.upcast()
}

pub fn detach(widget: &gtk::Widget) {
    let Some(parent) = widget.parent() else {
        return;
    };
    if let Some(paned) = parent.downcast_ref::<gtk::Paned>() {
        match paned.start_child().as_ref() == Some(widget) {
            true => paned.set_start_child(None::<&gtk::Widget>),
            false => paned.set_end_child(None::<&gtk::Widget>),
        }
    } else if let Some(bin) = parent.downcast_ref::<adw::Bin>() {
        bin.set_child(None::<&gtk::Widget>);
    }
}
