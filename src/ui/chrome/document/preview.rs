use super::super::Painter;
use super::{LINE, document_style};
use crate::geometry::Rect;
use crate::text::{SEMIBOLD, TextStyle, TextSystem};
use crate::ui::frame::PaneFrame;
use crate::workspace::{LineKind, PreviewLine};

const INDENT: f32 = 18.0;
const QUOTE_BAR: f32 = 3.0;
const SAMPLE: &str = "the quick brown fox jumps over a lazy dog";

pub(super) fn draw_preview(painter: &mut Painter, pane: &PaneFrame, lines: &[PreviewLine]) {
    let area = pane.terminal;
    let base = document_style(&painter.metrics);
    let mut y = area.y;
    for line in lines {
        if y > area.bottom() {
            break;
        }
        let style = line_style(base, line.kind);
        let height = (style.size * LINE).round();
        let x = area.x + line.indent as f32 * painter.metrics.px(INDENT);
        let room = (area.right() - x).max(style.size);
        for part in wrap(painter.text, &line.text, style, room) {
            let row = Rect::new(x, y, area.right() - x, height);
            draw_preview_row(painter, row, line.kind, &part);
            y += height;
        }
        if line.text.is_empty() {
            let row = Rect::new(x, y, area.right() - x, height);
            draw_preview_row(painter, row, line.kind, "");
            y += height;
        }
    }
}

fn draw_preview_row(painter: &mut Painter, row: Rect, kind: LineKind, part: &str) {
    let style = line_style(document_style(&painter.metrics), kind);
    let theme = painter.theme;
    let line = painter.metrics.line();
    let color = match kind {
        LineKind::Quote => theme.text_muted,
        LineKind::Heading(_) => theme.text,
        _ => theme.foreground,
    };
    match kind {
        LineKind::Code => painter.scene.fill(row, theme.hover, 0.0),
        LineKind::Quote => {
            let bar = Rect::new(
                row.x - painter.metrics.px(QUOTE_BAR * 3.0),
                row.y,
                painter.metrics.px(QUOTE_BAR),
                row.height,
            );
            painter.scene.fill(bar, theme.border_strong, 0.0);
        }
        LineKind::Rule => {
            let rule = Rect::new(row.x, row.centered_y(line).round(), row.width, line);
            painter.scene.fill(rule, theme.border_strong, 0.0);
        }
        _ => {}
    }
    if !part.is_empty() {
        let layout = painter.text.layout(part, style);
        painter.label(&layout, row.x, row, color);
    }
}

fn line_style(base: TextStyle, kind: LineKind) -> TextStyle {
    let grow = match kind {
        LineKind::Heading(1) => 1.8,
        LineKind::Heading(2) => 1.5,
        LineKind::Heading(3) => 1.25,
        LineKind::Heading(_) => 1.1,
        _ => return base,
    };
    TextStyle {
        size: (base.size * grow).round(),
        weight: SEMIBOLD,
    }
}

fn wrap(text: &mut TextSystem, line: &str, style: TextStyle, room: f32) -> Vec<String> {
    let sample = text.layout(SAMPLE, style);
    let average = (sample.width / SAMPLE.chars().count() as f32).max(1.0);
    let limit = ((room / average).floor() as usize).max(1);
    let mut parts = Vec::new();
    let mut current = String::new();
    for word in line.split(' ') {
        let used = current.chars().count();
        let wanted = word.chars().count();
        if used > 0 && used + 1 + wanted > limit {
            parts.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
        while current.chars().count() > limit {
            let cut = current
                .char_indices()
                .nth(limit)
                .map_or(current.len(), |(index, _)| index);
            let rest = current.split_off(cut);
            parts.push(std::mem::replace(&mut current, rest));
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}
