use super::ACCENT_HEIGHT;
use crate::geometry::Rect;
use crate::ui::chrome::Painter;
use crate::ui::frame::{PaneFrame, TabFrame};

const TAB_RADIUS: f32 = 6.0;

pub(super) fn draw_tab_fill(painter: &mut Painter, pane: &PaneFrame, tab: &TabFrame, glow: f32) {
    let theme = painter.theme;
    let solid = tab
        .color
        .filter(|_| tab.fill)
        .map(|swatch| theme.terminal_under(Some(swatch)));
    let radius = painter.metrics.px(TAB_RADIUS).max(pane.radius);
    let rect = tab.rect;
    let line = painter.metrics.line();
    let above_rule = Rect::new(rect.x, rect.y, rect.width, rect.height - line);
    let (shape, base) = match tab.active {
        true => (rect, theme.terminal_under(pane.tint)),
        false => (above_rule, theme.hover.faded(glow)),
    };
    painter.scene.fill_top(shape, solid.unwrap_or(base), radius);
    draw_tab_accent(painter, pane, tab, solid.is_some());
}

fn draw_tab_accent(painter: &mut Painter, pane: &PaneFrame, tab: &TabFrame, solid: bool) {
    let theme = painter.theme;
    let radius = painter.metrics.px(TAB_RADIUS).max(pane.radius);
    let rect = tab.rect;
    let current = tab.active && pane.focused;
    let height = painter.metrics.px(ACCENT_HEIGHT);
    let inset = if pane.radius > 0.0 {
        painter.metrics.line()
    } else {
        0.0
    };
    let top = rect.y + inset;
    let Some(swatch) = tab.color else {
        if current {
            let left = rect.x.max(pane.strip.tabs_area.x + inset);
            let reach =
                Rect::from_edges(left, top, rect.right(), top + rect.height + radius + height);
            painter.scene.push_clip(rect);
            painter.scene.border(reach, theme.accent, radius, height);
            painter.scene.pop_clip();
        }
        return;
    };
    if current && !solid {
        painter
            .scene
            .fill_top(rect, theme.swatch_tint(swatch), radius);
    }
    let width = (rect.width - radius * 2.0).max(0.0);
    let accent = Rect::new(rect.x + radius, top, width, height);
    painter.rule(accent, theme.swatch(swatch));
}
