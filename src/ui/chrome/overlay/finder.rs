use crate::geometry::Rect;
use crate::render::Scene;
use crate::text::TextSystem;
use crate::ui::chrome::{ChromeInput, Icon, Painter, centered};
use crate::ui::frame::FindPart;
use crate::ui::hit::Hit;
use crate::ui::metrics::UiMetrics;

use super::editor::draw_field;

const BLUR: f32 = 6.0;

pub fn draw_finder(scene: &mut Scene, text: &mut TextSystem, input: &ChromeInput) {
    let Some(finder) = &input.frame.finder else {
        return;
    };
    let mut painter = Painter::new(scene, text, input);
    let theme = painter.theme;
    painter.panel(finder.rect, BLUR);
    draw_field(&mut painter, &finder.field, finder.typing);
    if let Some(hint) = &finder.hint {
        painter.scene.push_clip(finder.field.text_area);
        let x = finder.field.text_x + painter.metrics.px(2.0);
        painter.label(hint, x, finder.field.rect, theme.text_faint);
        painter.scene.pop_clip();
    }
    if let Some((count, place)) = &finder.count {
        painter.label(
            count,
            place.centered_x(count.width),
            *place,
            theme.text_muted,
        );
    }
    let steps = [
        (finder.older, FindPart::Older, Icon::Up),
        (finder.newer, FindPart::Newer, Icon::Down),
    ];
    for (rect, part, icon) in steps {
        draw_step(&mut painter, rect, part, icon, finder.found);
    }
    painter.button(finder.close, Hit::Find(FindPart::Close), Icon::Close);
}

fn draw_step(painter: &mut Painter, rect: Rect, part: FindPart, icon: Icon, found: bool) {
    if found {
        return painter.button(rect, Hit::Find(part), icon);
    }
    let size = painter.metrics.px(UiMetrics::ICON);
    painter.icon(icon, centered(rect, size), painter.theme.text_faint);
}
