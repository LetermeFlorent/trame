use adw::prelude::*;
use gtk::graphene;
use trame::geometry::{Point, Rect};
use trame::session::SessionId;
use trame::ui::drop::{DropMark, DropZone};
use trame::workspace::{DropTarget, InstanceId, PaneId};

use crate::gnome::view::TermView;

const MARKER_WIDTH: f32 = 2.0;

pub type Spot = Option<(DropTarget, DropMark)>;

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

pub fn session_at(area: &gtk::Widget, x: f64, y: f64) -> Option<(SessionId, f64, f64)> {
    let picked = area.pick(x, y, gtk::PickFlags::DEFAULT)?;
    let view = picked.ancestor(TermView::static_type())?;
    let at = graphene::Point::new(x as f32, y as f32);
    let local = area.compute_point(&view, &at)?;
    let id = view.downcast::<TermView>().ok()?.session()?;
    Some((id, f64::from(local.x()), f64::from(local.y())))
}
