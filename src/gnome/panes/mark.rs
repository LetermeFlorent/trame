use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{cairo, graphene};
use trame::geometry::{Point, Rect};
use trame::theme::{Rgba, Theme};
use trame::ui::drop::{DropMark, DropZone};
use trame::workspace::{DropTarget, InstanceId, PaneId};

use crate::gnome::window::WindowCtx;

const OUTLINE_ALPHA: f64 = 0.6;
const OUTLINE_WIDTH: f64 = 1.0;
const MARKER_WIDTH: f32 = 2.0;

pub type Spot = Option<(DropTarget, DropMark)>;

#[derive(Default)]
pub struct MarkLayer {
    area: gtk::DrawingArea,
    shown: Rc<Cell<Option<DropMark>>>,
}

pub fn attach(ctx: &Rc<WindowCtx>) {
    let panes = ctx.panes.borrow();
    let layer = &panes.mark;
    layer.area.set_can_target(false);
    let (weak, shown) = (Rc::downgrade(ctx), Rc::clone(&layer.shown));
    layer.area.set_draw_func(move |_, cr, _, _| {
        if let (Some(c), Some(mark)) = (weak.upgrade(), shown.get()) {
            paint(cr, mark, &c.state.borrow().desk.theme);
        }
    });
    ctx.stack.add_overlay(&layer.area);
}

pub fn show(ctx: &WindowCtx, mark: Option<DropMark>) {
    let Ok(panes) = ctx.panes.try_borrow() else {
        return;
    };
    if panes.mark.shown.replace(mark) != mark {
        panes.mark.area.queue_draw();
    }
}

pub fn overlay_area(ctx: &Rc<WindowCtx>, widget: &impl IsA<gtk::Widget>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .can_target(false)
        .visible(false)
        .build();
    let weak = Rc::downgrade(ctx);
    area.set_draw_func(move |_, cr, w, h| {
        if let Some(c) = weak.upgrade() {
            let mark = DropMark::Area(Rect::new(0.0, 0.0, w as f32, h as f32));
            paint(cr, mark, &c.state.borrow().desk.theme);
        }
    });
    area.set_parent(widget);
    let child = area.clone();
    widget.connect_destroy(move |_| child.unparent());
    area
}

pub fn to_layer(ctx: &WindowCtx, widget: &gtk::Widget, mark: DropMark) -> Option<DropMark> {
    let moved = |r: Rect| {
        let at = graphene::Point::new(r.x, r.y);
        let at = widget.compute_point(&ctx.stack, &at)?;
        Some(Rect::new(at.x(), at.y(), r.width, r.height))
    };
    match mark {
        DropMark::Area(r) => moved(r).map(DropMark::Area),
        DropMark::Marker(r) => moved(r).map(DropMark::Marker),
    }
}

pub fn body_target(instance: InstanceId, pane: PaneId, body: Rect, at: Point) -> Spot {
    let zone = DropZone::at(body, at)?;
    let target = match zone {
        DropZone::Center => DropTarget::Swap { instance, pane },
        DropZone::Edge(edge) => DropTarget::Split {
            instance,
            pane,
            edge,
        },
    };
    Some((target, DropMark::Area(zone.area(body))))
}

pub fn bar_target(instance: InstanceId, pane: PaneId, tabs: &[Rect], at: Point) -> Spot {
    let index = tabs.iter().filter(|tab| tab.center().x < at.x).count();
    let x = (tabs.get(index).map(|tab| tab.x))
        .or_else(|| tabs.last().map(Rect::right))
        .unwrap_or_default();
    let height = tabs.first().map_or(0.0, |tab| tab.bottom());
    let marker = Rect::new((x - MARKER_WIDTH / 2.0).max(0.0), 0.0, MARKER_WIDTH, height);
    let target = DropTarget::Tabs {
        instance,
        pane,
        index: Some(index),
    };
    Some((target, DropMark::Marker(marker)))
}

pub fn tab_rects(bar: &gtk::Widget) -> Vec<Rect> {
    let mut found = Vec::new();
    let mut open = vec![bar.clone()];
    while let Some(widget) = open.pop() {
        if widget.type_().name() == "AdwTab" {
            let bounds = widget.compute_bounds(bar).filter(|_| widget.is_visible());
            found.extend(bounds.map(|b| Rect::new(b.x(), b.y(), b.width(), b.height())));
            continue;
        }
        let mut child = widget.first_child();
        while let Some(next) = child {
            child = next.next_sibling();
            open.push(next);
        }
    }
    found.sort_by(|a, b| a.x.total_cmp(&b.x));
    found
}

fn paint(cr: &cairo::Context, mark: DropMark, theme: &Theme) {
    let rect = |r: Rect| cr.rectangle(r.x.into(), r.y.into(), r.width.into(), r.height.into());
    match mark {
        DropMark::Area(r) => {
            rect(r);
            source(cr, theme.drop_target, 1.0);
            let _ = cr.fill_preserve();
            source(cr, theme.accent, OUTLINE_ALPHA);
            cr.set_line_width(OUTLINE_WIDTH);
            let _ = cr.stroke();
        }
        DropMark::Marker(r) => {
            rect(r);
            source(cr, theme.accent, 1.0);
            let _ = cr.fill();
        }
    }
}

fn source(cr: &cairo::Context, color: Rgba, alpha: f64) {
    let alpha = f64::from(color.a) * alpha;
    cr.set_source_rgba(color.r.into(), color.g.into(), color.b.into(), alpha);
}
