use super::{ChromeInput, Icon, Painter};
use crate::geometry::Rect;
use crate::render::Scene;
use crate::text::{REGULAR, SEMIBOLD, TextStyle, TextSystem};
use crate::ui::frame::PaneFrame;
use crate::ui::hit::Hit;
use crate::ui::metrics::UiMetrics;
use crate::workspace::{Document, LineKind, PreviewLine, shown_text};

const FONT: f32 = 13.5;
const LINE: f32 = 1.55;
const INDENT: f32 = 18.0;
const QUOTE_BAR: f32 = 3.0;
const CURSOR: f32 = 1.5;
const SAMPLE: &str = "the quick brown fox jumps over a lazy dog";

pub fn document_style(metrics: &UiMetrics) -> TextStyle {
    TextStyle {
        size: FONT * metrics.scale,
        weight: REGULAR,
    }
}

pub fn document_line(metrics: &UiMetrics) -> f32 {
    (document_style(metrics).size * LINE).round()
}

pub fn document_rows(pane: &PaneFrame, metrics: &UiMetrics) -> usize {
    (pane.terminal.height / document_line(metrics))
        .floor()
        .max(1.0) as usize
}

pub fn draw_document(
    scene: &mut Scene,
    text: &mut TextSystem,
    input: &ChromeInput,
    pane: &PaneFrame,
    document: &Document,
) {
    let mut painter = Painter::new(scene, text, input);
    painter.scene.push_clip(pane.body);
    match document.preview() {
        Some(lines) => draw_preview(
            &mut painter,
            pane,
            &lines[document.first().min(lines.len())..],
        ),
        None => draw_source(&mut painter, pane, document, input.view.window_focused),
    }
    if let Some(toggle) = pane.toggle {
        let editing = document.preview().is_none();
        if editing {
            let radius = painter.metrics.px(UiMetrics::RADIUS);
            painter.scene.fill(toggle, painter.theme.hover, radius);
        }
        painter.button(toggle, Hit::DocumentMode(pane.id), Icon::Pencil);
    }
    painter.scene.pop_clip();
}

fn draw_source(painter: &mut Painter, pane: &PaneFrame, document: &Document, focused: bool) {
    let theme = painter.theme;
    let style = document_style(&painter.metrics);
    let height = document_line(&painter.metrics);
    let area = pane.terminal;
    let (cursor_line, cursor_column) = document.cursor();
    let color = match document.is_editable() {
        true => theme.foreground,
        false => theme.text_muted,
    };
    let shown = document_rows(pane, &painter.metrics) + 1;
    for (offset, line) in document
        .lines()
        .iter()
        .skip(document.first())
        .take(shown)
        .enumerate()
    {
        let row = Rect::new(area.x, area.y + offset as f32 * height, area.width, height);
        let layout = painter.text.layout(&shown_text(line), style);
        painter.label(&layout, row.x, row, color);
        let here = document.first() + offset == cursor_line;
        if here && focused && pane.focused && document.takes_input() {
            let before = painter
                .text
                .layout(&shown_text(&line[..cursor_column]), style);
            let width = painter.metrics.px(CURSOR).max(1.0);
            let caret = Rect::new((row.x + before.width).round(), row.y, width, height);
            painter.scene.fill(caret, theme.accent, 0.0);
        }
    }
}

fn draw_preview(painter: &mut Painter, pane: &PaneFrame, lines: &[PreviewLine]) {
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
            draw_preview_row(painter, row, line.kind, &part, style);
            y += height;
        }
        if line.text.is_empty() {
            let row = Rect::new(x, y, area.right() - x, height);
            draw_preview_row(painter, row, line.kind, "", style);
            y += height;
        }
    }
}

fn draw_preview_row(
    painter: &mut Painter,
    row: Rect,
    kind: LineKind,
    part: &str,
    style: TextStyle,
) {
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
