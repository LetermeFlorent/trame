mod preview;

use super::{ChromeInput, Icon, Painter};
use crate::geometry::{Point, Rect};
use crate::render::Scene;
use crate::text::{ImageKey, REGULAR, TextStyle, TextSystem};
use crate::theme::Rgba;
use crate::ui::frame::PaneFrame;
use crate::ui::hit::Hit;
use crate::ui::metrics::UiMetrics;
use crate::ui::terminal::preview_fit;
use crate::workspace::{Document, Picture, Ruler, Shown, Spot, shown_text};

const FONT: f32 = 13.5;
const LINE: f32 = 1.55;
const CURSOR: f32 = 1.5;
const ENDED: f32 = 0.25;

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

pub fn with_ruler<T>(
    text: &mut TextSystem,
    metrics: &UiMetrics,
    pane: &PaneFrame,
    act: impl FnOnce(&mut Ruler) -> T,
) -> T {
    let style = document_style(metrics);
    act(&mut Ruler {
        room: pane.terminal.width - metrics.px(CURSOR),
        rows: document_rows(pane, metrics),
        advance: &mut |c| match c {
            '\r' => 0.0,
            '\t' => shown_text("\t").len() as f32 * text.advance(' ', style),
            _ => text.advance(c, style),
        },
    })
}

pub fn document_spot(
    text: &mut TextSystem,
    metrics: &UiMetrics,
    pane: &PaneFrame,
    document: &Document,
    point: Point,
) -> Option<Spot> {
    let style = document_style(metrics);
    let offset = ((point.y - pane.terminal.y) / document_line(metrics)).max(0.0) as usize;
    let shown = document.shown();
    let row = shown.get(offset).or(shown.last())?;
    let line = &document.lines()[row.line][row.start..row.end];
    let wanted = point.x - pane.terminal.x;
    let mut width = |end: usize| text.layout(&shown_text(&line[..end]), style).width;
    let mut stops: Vec<usize> = line.char_indices().map(|(at, _)| at).collect();
    if row.last {
        stops.push(line.len());
    }
    let past = stops.partition_point(|stop| width(*stop) < wanted);
    let nearest = match past {
        0 => 0,
        _ if past == stops.len() => past - 1,
        _ if wanted - width(stops[past - 1]) < width(stops[past]) - wanted => past - 1,
        _ => past,
    };
    Some((
        row.line,
        row.start + stops.get(nearest).copied().unwrap_or(0),
    ))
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
    let color = match document.is_editable() {
        true => theme.foreground,
        false => theme.text_muted,
    };
    let caret = (focused && pane.focused && document.takes_input()).then(|| document.cursor());
    for (offset, shown) in document.shown().iter().enumerate() {
        let row = Rect::new(area.x, area.y + offset as f32 * height, area.width, height);
        let line = &document.lines()[shown.line];
        let mut x_of = |column: usize| {
            let before = shown_text(&line[shown.start..column]);
            row.x + painter.text.layout(&before, style).width
        };
        if let Some((from, to)) = document.selection().and_then(|edges| part(shown, edges)) {
            let (left, mut right) = (x_of(from), x_of(to.unwrap_or(shown.end)));
            if to.is_none() && shown.last {
                right += height * ENDED;
            }
            let picked = Rect::new(left, row.y, right - left, height);
            painter.scene.fill(picked, theme.selection, 0.0);
        }
        let layout = painter
            .text
            .layout(&shown_text(&line[shown.start..shown.end]), style);
        painter.label(&layout, row.x, row, color);
        if let Some(caret) = caret.filter(|caret| shown.holds(*caret)) {
            let before = shown_text(&line[shown.start..caret.1]);
            let before = painter.text.layout(&before, style).width;
            let width = painter.metrics.px(CURSOR).max(1.0);
            let caret = Rect::new((row.x + before).round(), row.y, width, height);
            painter.scene.fill(caret, theme.accent, 0.0);
        }
    }
}

fn part(shown: &Shown, (from, to): (Spot, Spot)) -> Option<(usize, Option<usize>)> {
    let (first, last) = ((shown.line, shown.start), (shown.line, shown.end));
    if to <= first || from > last || (from == last && !shown.last) {
        return None;
    }
    Some((from.max(first).1, (to <= last).then_some(to.1)))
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
