mod fill;

use super::{Icon, Painter};
use crate::geometry::Rect;
use crate::text::TextLayout;
use crate::theme::{Emblem, Rgba};
use crate::ui::frame::{HostBadge, PaneFrame, TabFrame};
use crate::ui::hit::Hit;
use fill::draw_tab_fill;

const ACCENT_HEIGHT: f32 = 2.0;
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
    painter.button(strip.split_down, Hit::SplitDown(pane.id), Icon::SplitDown);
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
