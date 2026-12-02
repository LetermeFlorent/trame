use std::sync::Arc;

use super::PaneContext;
use super::badge::{self, HostBadge, HostText};
use super::widths::{TabSizing, fit_widths, scroll_offset};
use crate::geometry::Rect;
use crate::session::SessionId;
use crate::text::{TextLayout, TextSystem};
use crate::theme::Swatch;
use crate::ui::frame::fit_label;
use crate::ui::metrics::UiMetrics;
use crate::ui::motion::MotionKey;
use crate::workspace::{Pane, PaneId};

const BUTTON_GAP: f32 = 2.0;
const BUTTON_MARGIN: f32 = 6.0;
const STRIP_BUTTON: f32 = 18.0;

#[derive(Clone, Debug)]
pub struct TabFrame {
    pub id: SessionId,
    pub index: usize,
    pub rect: Rect,
    pub close: Rect,
    pub label: Arc<TextLayout>,
    pub label_x: f32,
    pub active: bool,
    pub color: Option<Swatch>,
    pub fill: bool,
    pub working: bool,
    pub waiting: bool,
}

#[derive(Clone, Debug)]
pub struct TabStrip {
    pub rect: Rect,
    pub tabs_area: Rect,
    pub tabs: Vec<TabFrame>,
    pub host: Option<HostBadge>,
    pub new_tab: Rect,
    pub split: Rect,
}

impl TabStrip {
    pub fn insertion_index(&self, x: f32) -> usize {
        self.tabs
            .iter()
            .position(|tab| x < tab.rect.center().x)
            .unwrap_or(self.tabs.len())
    }
}

pub(super) struct StripPlacement<'a> {
    pub(super) pane_id: PaneId,
    pub(super) pane: &'a Pane,
    pub(super) bar: Rect,
    pub(super) target: Rect,
    pub(super) grows: bool,
}

struct Controls {
    tabs_area: Rect,
    badge: Option<Rect>,
    new_tab: Rect,
    split: Rect,
}

pub(super) fn layout_strip(cx: &mut PaneContext, placement: StripPlacement) -> TabStrip {
    let active = placement.pane.active_tab();
    let host = active
        .and_then(|tab| cx.workspace.tab_host(tab))
        .map(|host| HostText::measure(cx.text, &cx.metrics, host.label()));
    let controls = controls(&cx.metrics, placement.bar, host.as_ref());
    let target_area = self::controls(&cx.metrics, placement.target, host.as_ref()).tabs_area;
    let tabs = layout_tabs(cx, &placement, controls.tabs_area, target_area.width);
    let host = host
        .zip(controls.badge)
        .map(|(host, rect)| badge::place(cx.text, &cx.metrics, &host, rect));
    TabStrip {
        rect: placement.bar,
        tabs_area: controls.tabs_area,
        tabs,
        host,
        new_tab: controls.new_tab,
        split: controls.split,
    }
}

fn controls(metrics: &UiMetrics, rect: Rect, host: Option<&HostText>) -> Controls {
    let button = metrics.px(STRIP_BUTTON);
    let margin = metrics.px(BUTTON_MARGIN);
    let split = rect.square_at(rect.right() - margin - button, button);
    let new_tab = rect.square_at(split.x - metrics.px(BUTTON_GAP) - button, button);
    let end = new_tab.x - margin;
    let badge = host.map(|host| {
        let width = badge::width(metrics, host, end - rect.x);
        Rect::from_edges(end - width, rect.y, end, rect.bottom())
    });
    let tabs_end = badge.map_or(end, |badge| badge.x - margin);
    Controls {
        tabs_area: Rect::from_edges(rect.x, rect.y, tabs_end, rect.bottom()),
        badge,
        new_tab,
        split,
    }
}

fn layout_tabs(
    cx: &mut PaneContext,
    placement: &StripPlacement,
    area: Rect,
    available: f32,
) -> Vec<TabFrame> {
    let sizing = TabSizing::new(&cx.metrics);
    let pane = placement.pane;
    let titles: Vec<String> = pane.tabs.iter().map(|tab| (cx.title)(*tab)).collect();
    let natural = natural_widths(cx.text, &sizing, &titles, pane.even);
    let widths = fit_widths(&natural, available, sizing.minimum);
    let mut x = -scroll_offset(&widths, pane.active, available);
    let mut frames = Vec::with_capacity(widths.len());
    for (index, (tab, width)) in pane.tabs.iter().zip(&widths).enumerate() {
        let target = Rect::new(x, 0.0, *width, area.height);
        let start = Rect::new(x, 0.0, 0.0, area.height);
        let key = MotionKey::Tab(placement.pane_id, *tab);
        let rect = cx
            .motion
            .place(key, target, placement.grows.then_some(start))
            .translated(area.x, area.y);
        frames.push(TabFrame {
            id: *tab,
            index,
            rect,
            close: sizing.close_rect(rect),
            label: fit_label(cx.text, &titles[index], sizing.style, width - sizing.fixed),
            label_x: rect.x + sizing.padding,
            active: index == pane.active,
            color: None,
            fill: false,
            working: false,
            waiting: false,
        });
        x += width;
    }
    frames
}

fn natural_widths(
    text: &mut TextSystem,
    sizing: &TabSizing,
    titles: &[String],
    even: bool,
) -> Vec<f32> {
    let mut natural: Vec<f32> = titles
        .iter()
        .map(|title| sizing.natural(text, title))
        .collect();
    if even {
        let widest = natural.iter().copied().fold(0.0, f32::max);
        natural.fill(widest);
    }
    natural
}
