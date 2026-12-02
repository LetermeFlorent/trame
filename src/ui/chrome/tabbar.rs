use super::{Icon, Painter};
use crate::geometry::Rect;
use crate::text::TextLayout;
use crate::theme::{Emblem, Rgba};
use crate::ui::frame::{HostBadge, PaneFrame, TabFrame};
use crate::ui::hit::Hit;

const ACCENT_HEIGHT: f32 = 2.0;
const TAB_RADIUS: f32 = 6.0;
const SEPARATOR_INSET: f32 = 7.0;

pub(super) fn draw(painter: &mut Painter, pane: &PaneFrame) {
    let theme = painter.theme;
    let line = painter.metrics.line();
    let strip = &pane.strip;
    if pane.radius > 0.0 {
        painter.rule(pane.rect, theme.chrome);
        let terminal = theme.terminal_under(pane.tint);
        painter.scene.fill(pane.card, terminal, pane.radius);
        painter
            .scene
            .fill_top(strip.rect, theme.tab_bar, pane.radius);
    } else {
        painter.rule(strip.rect, theme.tab_bar);
    }
    painter.rule(
        Rect::new(
            strip.rect.x,
            strip.rect.bottom() - line,
            strip.rect.width,
            line,
        ),
        theme.border,
    );
    painter.scene.push_clip(strip.tabs_area);
    for (index, tab) in strip.tabs.iter().enumerate() {
        let before_active = strip.tabs.get(index + 1).is_some_and(|next| next.active);
        draw_tab(painter, pane, tab, before_active);
    }
    painter.scene.pop_clip();
    if let Some(host) = &strip.host {
        draw_host(painter, host);
    }
    painter.button(strip.new_tab, Hit::NewTab(pane.id), Icon::Plus);
    painter.button(strip.split, Hit::Split(pane.id), Icon::SplitRight);
}

fn draw_tab(painter: &mut Painter, pane: &PaneFrame, tab: &TabFrame, before_active: bool) {
    let theme = painter.theme;
    let rect = tab.rect;
    let glow = painter.glow(Hit::Tab(pane.id, tab.id));
    painter.scene.push_clip(rect);
    draw_tab_fill(painter, pane, tab, glow);
    if !tab.active && !before_active {
        draw_separator(painter, rect);
    }
    let color = theme.label_text(tab.active, glow);
    if !painter.renaming(|editor| editor.renames_tab(pane.id, tab.id)) {
        painter.label(&tab.label, tab.label_x, rect, color);
    }
    if tab.waiting {
        underline(painter, &tab.label, tab.label_x, rect, theme.accent);
    }
    if tab.working {
        painter.scene.push_opacity(1.0 - glow);
        painter.weaving(tab.close, None);
        painter.scene.pop_opacity();
    }
    let close_opacity = if tab.active && !tab.working {
        1.0
    } else {
        glow
    };
    painter.scene.push_opacity(close_opacity);
    painter.small_inked(tab.close, Hit::TabClose(pane.id, tab.id), Icon::Close, None);
    painter.scene.pop_opacity();
    painter.scene.pop_clip();
}

fn draw_tab_fill(painter: &mut Painter, pane: &PaneFrame, tab: &TabFrame, glow: f32) {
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

pub(super) fn underline(
    painter: &mut Painter,
    label: &TextLayout,
    x: f32,
    rect: Rect,
    color: Rgba,
) {
    let height = painter.metrics.px(ACCENT_HEIGHT);
    let bottom = rect.bottom() - painter.metrics.line() - height;
    painter.rule(Rect::new(x, bottom - height, label.width, height), color);
}

fn draw_host(painter: &mut Painter, host: &HostBadge) {
    let color = painter.theme.text_muted;
    painter.icon(Icon::Emblem(Emblem::Globe), host.icon, color);
    if let Some(label) = &host.label {
        painter.label(label, host.label_x, host.rect, color);
    }
}

fn draw_separator(painter: &mut Painter, rect: Rect) {
    let line = painter.metrics.line();
    let inset = painter.metrics.px(SEPARATOR_INSET);
    let separator = Rect::new(
        rect.right() - line,
        rect.y + inset,
        line,
        rect.height - inset * 2.0,
    );
    let border = painter.theme.border;
    painter.rule(separator, border);
}
