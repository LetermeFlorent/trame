use unicode_width::UnicodeWidthChar;

use super::GridPaint;
use super::cursor::bar_width;
use crate::geometry::{Point, Rect};
use crate::render::Scene;
use crate::term::Marks;
use crate::text::{CellMetrics, CellText, TextSystem};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preedit {
    pub text: String,
    pub cursor: Option<(usize, usize)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreeditPlace {
    pub area: Rect,
    pub caret: Option<Rect>,
}

impl Preedit {
    pub fn place(
        &self,
        cell: Rect,
        (left, right): (f32, f32),
        metrics: &CellMetrics,
    ) -> PreeditPlace {
        let width_of = |text: &str| {
            text.chars().filter_map(|ch| ch.width()).sum::<usize>() as f32 * metrics.width
        };
        let width = width_of(&self.text);
        let x = cell.x.min(right - width).max(left);
        let thin = bar_width(metrics);
        let caret = self
            .cursor
            .and_then(|(_, end)| self.text.get(..end))
            .map(|before| Rect::new(x + width_of(before), cell.y, thin, cell.height));
        PreeditPlace {
            area: Rect::new(x, cell.y, width, cell.height),
            caret,
        }
    }
}

pub(super) fn draw_preedit(
    scene: &mut Scene,
    text: &mut TextSystem,
    grid: &GridPaint,
    origin: Point,
) {
    let paint = grid.paint;
    let (Some(preedit), Some(caret)) = (paint.preedit, paint.screen.caret) else {
        return;
    };
    let metrics = &grid.metrics;
    let right = paint.origin.x + paint.screen.cols as f32 * metrics.width;
    let place = preedit.place(
        caret.rect(origin, metrics),
        (paint.origin.x, right),
        metrics,
    );
    let area = place.area;
    scene.fill(area, grid.theme.terminal, 0.0);
    let mut x = area.x;
    for ch in preedit.text.chars() {
        let columns = ch.width().unwrap_or(0) as u8;
        if columns == 0 {
            continue;
        }
        let glyph = CellText {
            ch,
            marks: Marks::default(),
            bold: false,
            italic: false,
            columns,
        };
        text.draw_cell(scene, glyph, Point::new(x, area.y), grid.theme.foreground);
        x += f32::from(columns) * metrics.width;
    }
    draw_marks(scene, grid, &place);
}

fn draw_marks(scene: &mut Scene, grid: &GridPaint, place: &PreeditPlace) {
    let metrics = &grid.metrics;
    let area = place.area;
    let thickness = metrics.underline_thickness.max(1.0);
    let underline = Rect::new(
        area.x,
        area.y + metrics.underline_position,
        area.width,
        thickness,
    );
    scene.fill(underline, grid.theme.foreground, 0.0);
    if let Some(caret) = place.caret {
        scene.fill(caret, grid.theme.accent, 0.0);
    }
}
