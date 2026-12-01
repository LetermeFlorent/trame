use std::sync::Arc;

use crate::geometry::{Point, Rect};
use crate::text::{TextLayout, TextSystem};
use crate::ui::frame::FrameInput;
use crate::ui::hit::Hit;
use crate::ui::metrics::UiMetrics;

const LABEL_GAP: f32 = 2.0;
const STACK_GAP: f32 = 4.0;
const ABOVE_SETTINGS: usize = 2;

#[derive(Clone, Debug)]
pub struct FooterButton {
    pub rect: Rect,
    pub icon: Rect,
    pub label: Arc<TextLayout>,
    pub label_x: f32,
}

#[derive(Clone, Debug)]
pub struct FooterFrame {
    pub rect: Rect,
    pub settings: FooterButton,
    pub about: FooterButton,
    pub new_window: FooterButton,
    pub update: Option<FooterButton>,
}

impl FooterFrame {
    pub fn above(&self, rect: Rect) -> Rect {
        Rect::from_edges(rect.x, rect.y, rect.right(), self.rect.y.max(rect.y))
    }

    pub fn buttons(&self) -> impl Iterator<Item = (Hit, &FooterButton)> {
        [
            (Hit::Settings, Some(&self.settings)),
            (Hit::About, Some(&self.about)),
            (Hit::NewWindow, Some(&self.new_window)),
            (Hit::Update, self.update.as_ref()),
        ]
        .into_iter()
        .filter_map(|(hit, button)| Some((hit, button?)))
    }

    pub fn button(&self, hit: Hit) -> Option<&FooterButton> {
        self.buttons()
            .find(|(shown, _)| *shown == hit)
            .map(|(_, button)| button)
    }

    pub(in crate::ui::frame) fn hit(&self, point: Point) -> Hit {
        self.buttons()
            .find(|(_, button)| button.rect.contains(point))
            .map_or(Hit::Sidebar, |(hit, _)| hit)
    }
}

pub(crate) fn layout_footer(text: &mut TextSystem, input: &FrameInput, side: Rect) -> FooterFrame {
    let metrics = &input.metrics;
    let line = metrics.line();
    let size = metrics.px(UiMetrics::BUTTON);
    let stack = metrics.px(STACK_GAP);
    let gap = ((metrics.spaced(UiMetrics::SIDEBAR_HEADER) - line - size) / 2.0)
        .floor()
        .max(0.0);
    let above = ABOVE_SETTINGS + usize::from(input.update.is_some());
    let extra = above as f32 * (size + stack);
    let shown = side.height - metrics.hidden_bottom(input.maximized);
    let height = (line + size + extra + 2.0 * gap).min(shown);
    let rect = Rect::new(side.x, side.y + shown - height, side.width, height);
    let inset = (metrics.px(UiMetrics::RAIL_WIDTH) - size) / 2.0;
    let width = (side.width - 2.0 * inset).max(size);
    let place = |y: f32| Rect::new(side.x + inset, y, width, size).snapped();
    let settings = place(rect.bottom() - gap - size);
    let about = place(settings.y - stack - size);
    let new_window = place(about.y - stack - size);
    let update = input
        .update
        .map(|label| button(text, metrics, place(new_window.y - stack - size), label));
    let strings = input.strings;
    FooterFrame {
        rect,
        settings: button(text, metrics, settings, strings.settings),
        about: button(text, metrics, about, strings.about),
        new_window: button(text, metrics, new_window, strings.new_window),
        update,
    }
}

fn button(text: &mut TextSystem, metrics: &UiMetrics, rect: Rect, label: &str) -> FooterButton {
    let icon = Rect::new(rect.x, rect.y, rect.height, rect.height);
    FooterButton {
        rect,
        icon,
        label: text.layout(label, metrics.label()),
        label_x: icon.right() + metrics.px(LABEL_GAP),
    }
}
