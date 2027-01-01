use std::sync::Arc;

use super::editor::{FieldFrame, place_field};
use super::{FrameLayout, PaneFrame};
use crate::geometry::{Point, Rect};
use crate::input::TextField;
use crate::text::{TextLayout, TextSystem};
use crate::ui::hit::Hit;
use crate::ui::metrics::UiMetrics;

const WIDTH: f32 = 340.0;
const MARGIN: f32 = 8.0;
const PAD: f32 = 4.0;
const LEAST_FIELD: f32 = 90.0;
const USUAL_COUNT: &str = "00 / 00";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindPart {
    Bar,
    Field,
    Older,
    Newer,
    Close,
}

pub struct FinderRequest<'a> {
    pub field: &'a TextField,
    pub typing: bool,
    pub hint: &'a str,
    pub count: &'a str,
    pub found: bool,
}

#[derive(Clone, Debug)]
pub struct FinderFrame {
    pub rect: Rect,
    pub field: FieldFrame,
    pub typing: bool,
    pub hint: Option<Arc<TextLayout>>,
    pub count: Option<(Arc<TextLayout>, Rect)>,
    pub older: Rect,
    pub newer: Rect,
    pub close: Rect,
    pub found: bool,
}

impl FinderFrame {
    pub(in crate::ui::frame) fn hit(&self, point: Point) -> Option<Hit> {
        if !self.rect.contains(point) {
            return None;
        }
        let parts = [
            (self.older, FindPart::Older),
            (self.newer, FindPart::Newer),
            (self.close, FindPart::Close),
            (self.field.rect, FindPart::Field),
        ];
        let part = parts.into_iter().find(|(rect, _)| rect.contains(point));
        Some(Hit::Find(part.map_or(FindPart::Bar, |(_, part)| part)))
    }
}

impl FrameLayout {
    pub fn place_finder(&mut self, text: &mut TextSystem, request: &FinderRequest) {
        let pane = self.panes.iter().find(|pane| pane.focused);
        self.finder = pane.map(|pane| layout(text, &self.metrics, pane, request));
    }
}

fn layout(
    text: &mut TextSystem,
    metrics: &UiMetrics,
    pane: &PaneFrame,
    request: &FinderRequest,
) -> FinderFrame {
    let (margin, pad) = (metrics.px(MARGIN), metrics.px(PAD));
    let button = metrics.px(UiMetrics::BUTTON);
    let room = pane.body.inset(margin);
    let width = metrics.px(WIDTH).min(room.width);
    let rect = Rect::new(room.right() - width, room.y, width, button + 2.0 * pad);
    let inner = rect.inset(pad);
    let (rest, close) = split_right(inner, button);
    let (rest, newer) = split_right(rest, button);
    let (rest, older) = split_right(rest, button);
    let count = text.layout(request.count, metrics.caption());
    let usual = text.layout(USUAL_COUNT, metrics.caption()).width;
    let taken = count.width.max(usual).ceil() + 2.0 * pad;
    let fits = rest.width - taken >= metrics.px(LEAST_FIELD);
    let (rest, place) = split_right(rest, if fits { taken } else { 0.0 });
    let hint = request.field.text().is_empty();
    FinderFrame {
        rect,
        field: place_field(text, metrics, rest, rest, request.field),
        typing: request.typing,
        hint: hint.then(|| text.layout(request.hint, metrics.label())),
        count: fits.then_some((count, place)),
        older,
        newer,
        close,
        found: request.found,
    }
}

fn split_right(rect: Rect, width: f32) -> (Rect, Rect) {
    let (left, right) = rect.split_left(rect.width - width.min(rect.width));
    (left, right)
}
