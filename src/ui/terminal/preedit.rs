use unicode_width::UnicodeWidthChar;

use super::GridPaint;
use crate::geometry::{Point, Rect};
use crate::render::Scene;
use crate::term::Marks;
use crate::text::{CellMetrics, CellText, TextSystem};

const CARET_RATIO: f32 = 1.0 / 7.0;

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
        let thin = (metrics.font_size * CARET_RATIO).round().max(1.0);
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
    place: &PreeditPlace,
    preedit: &str,
) {
    let metrics = &grid.metrics;
    let color = grid.theme.foreground;
    let area = place.area;
    scene.fill(area, grid.theme.terminal, 0.0);
    let mut x = area.x;
    for ch in preedit.chars() {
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
        text.draw_cell(scene, glyph, Point::new(x, area.y), color);
        x += f32::from(columns) * metrics.width;
    }
    let thickness = metrics.underline_thickness.max(1.0);
    let underline = Rect::new(
        area.x,
        area.y + metrics.underline_position,
        area.width,
        thickness,
    );
    scene.fill(underline, color, 0.0);
    if let Some(caret) = place.caret {
        scene.fill(caret, grid.theme.accent, 0.0);
    }
}
