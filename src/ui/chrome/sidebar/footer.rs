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
    for (hit, button) in footer.buttons() {
        if let Some(icon) = plain_icon(hit) {
            draw_plain(painter, button, hit, icon, reveal);
        }
    }
    let settings = &footer.settings;
    draw_backdrop(painter, settings.rect, Hit::Settings, open, None);
    let color = match open {
        true => theme.text,
        false => theme.muted_text(painter.glow(Hit::Settings)),
    };
    draw_content(painter, settings, Icon::Gear, color, reveal);
}

fn plain_icon(hit: Hit) -> Option<Icon> {
    match hit {
        Hit::Update => Some(Icon::Update),
        Hit::NewWindow => Some(Icon::Window),
        Hit::About => Some(Icon::Info),
        _ => None,
    }
}

fn draw_plain(painter: &mut Painter, button: &FooterButton, hit: Hit, icon: Icon, reveal: f32) {
    draw_backdrop(painter, button.rect, hit, false, None);
    let color = painter.theme.muted_text(painter.glow(hit));
    draw_content(painter, button, icon, color, reveal);
}

fn draw_content(
    painter: &mut Painter,
    button: &FooterButton,
    icon: Icon,
    color: Rgba,
    reveal: f32,
) {
    let size = painter.metrics.px(UiMetrics::ICON);
    painter.icon(icon, centered(button.icon, size), color);
    if reveal > 0.0 {
        painter.scene.push_clip(button.rect);
        painter.scene.push_opacity(reveal);
        painter.label(&button.label, button.label_x, button.rect, color);
        painter.scene.pop_opacity();
        painter.scene.pop_clip();
    }
}
