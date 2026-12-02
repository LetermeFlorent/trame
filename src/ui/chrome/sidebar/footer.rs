use super::draw_backdrop;
use crate::geometry::Rect;
use crate::theme::Rgba;
use crate::ui::chrome::{Icon, Painter, centered};
use crate::ui::frame::{FooterButton, FooterFrame};
use crate::ui::hit::Hit;
use crate::ui::metrics::UiMetrics;

pub(in crate::ui::chrome) fn draw_footer(
    painter: &mut Painter,
    footer: &FooterFrame,
    open: bool,
    reveal: f32,
) {
    let theme = painter.theme;
    let line = painter.metrics.line();
    let rect = footer.rect;
    painter.rule(
        Rect::new(rect.x, rect.y, rect.width - line, line),
        theme.border,
    );
    let size = painter.metrics.px(UiMetrics::ICON);
    for (hit, button) in footer.buttons() {
        let selected = open && hit == Hit::Settings;
        draw_backdrop(painter, button.rect, hit, selected, None);
        let color = match selected {
            true => theme.text,
            false => theme.muted_text(painter.glow(hit)),
        };
        painter.icon(footer_icon(hit), centered(button.icon, size), color);
        draw_label(painter, button, color, reveal);
    }
}

fn footer_icon(hit: Hit) -> Icon {
    match hit {
        Hit::Update => Icon::Update,
        Hit::NewWindow => Icon::Window,
        Hit::About => Icon::Info,
        _ => Icon::Gear,
    }
}

fn draw_label(painter: &mut Painter, button: &FooterButton, color: Rgba, reveal: f32) {
    if reveal > 0.0 {
        painter.scene.push_clip(button.rect);
        painter.scene.push_opacity(reveal);
        painter.label(&button.label, button.label_x, button.rect, color);
        painter.scene.pop_opacity();
        painter.scene.pop_clip();
    }
}
