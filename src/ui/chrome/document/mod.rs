mod preview;

use super::{ChromeInput, Icon, Painter};
use crate::geometry::Rect;
use crate::render::Scene;
use crate::text::{ImageKey, REGULAR, TextStyle, TextSystem};
use crate::theme::Rgba;
use crate::ui::frame::PaneFrame;
use crate::ui::hit::Hit;
use crate::ui::metrics::UiMetrics;
use crate::ui::terminal::preview_fit;
use crate::workspace::{Document, Picture, shown_text};

const FONT: f32 = 13.5;
const LINE: f32 = 1.55;
const CURSOR: f32 = 1.5;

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
    if let Some(picture) = document.picture() {
        draw_picture(&mut painter, pane, picture);
        painter.scene.pop_clip();
        return;
    }
    match document.preview() {
        Some(lines) => preview::draw_preview(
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

fn draw_picture(painter: &mut Painter, pane: &PaneFrame, picture: &Picture) {
    let Some(id) = pane.active else {
        return;
    };
    let side = painter.text.max_image_side();
    let (target, max_w, max_h) = preview_fit(pane.terminal, picture.width, picture.height, side);
    let key = ImageKey {
        id: id.0 << 24,
        width: target.width.round() as u32,
        height: target.height.round() as u32,
    };
    if let Some(region) = painter
        .text
        .queued_image(key, (max_w, max_h), &picture.bytes)
    {
        painter.scene.glyph(region, target.x, target.y, Rgba::WHITE);
    }
}
