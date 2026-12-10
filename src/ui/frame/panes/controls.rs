use super::badge::{self, HostText};
use crate::geometry::Rect;
use crate::ui::metrics::UiMetrics;

const BUTTON_GAP: f32 = 2.0;
const BUTTON_MARGIN: f32 = 6.0;
const STRIP_BUTTON: f32 = 18.0;

pub(super) struct Controls {
    pub(super) tabs_area: Rect,
    pub(super) badge: Option<Rect>,
    pub(super) new_tab: Rect,
    pub(super) split: Rect,
    pub(super) split_down: Rect,
}

impl Controls {
    pub(super) fn place(metrics: &UiMetrics, rect: Rect, host: Option<&HostText>) -> Self {
        let button = metrics.px(STRIP_BUTTON);
        let margin = metrics.px(BUTTON_MARGIN);
        let split = rect.square_at(rect.right() - margin - button, button);
        let split_down = rect.square_at(split.x - metrics.px(BUTTON_GAP) - button, button);
        let new_tab = rect.square_at(split_down.x - metrics.px(BUTTON_GAP) - button, button);
        let end = new_tab.x - margin;
        let badge = host.map(|host| {
            let width = badge::width(metrics, host, end - rect.x);
            Rect::from_edges(end - width, rect.y, end, rect.bottom())
        });
        let tabs_end = badge.map_or(end, |badge| badge.x - margin);
        Self {
            tabs_area: Rect::from_edges(rect.x, rect.y, tabs_end, rect.bottom()),
            badge,
            new_tab,
            split,
            split_down,
        }
    }
}
