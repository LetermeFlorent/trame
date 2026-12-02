use crate::geometry::{Point, Rect};
use crate::render::Scene;
use crate::term::{CursorShape, Flags, Screen};
use crate::text::CellMetrics;
use crate::theme::Theme;

use super::GridPaint;

const BAR_RATIO: f32 = 1.0 / 7.0;
const HOLLOW_STROKE_RATIO: f32 = 0.5;

pub(super) fn bar_width(metrics: &CellMetrics) -> f32 {
    (metrics.font_size * BAR_RATIO).round().max(1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorPlace {
    pub row: usize,
    pub col: usize,
    pub columns: usize,
    pub shape: CursorShape,
}

impl CursorPlace {
    pub fn locate(screen: &Screen) -> Option<Self> {
        Self::caret(screen).filter(|_| screen.cursor().visible)
    }

    pub fn caret(screen: &Screen) -> Option<Self> {
        let view = screen.cursor();
        let grid = screen.grid();
        let row = view.row + grid.display_offset();
        if row >= grid.rows() || grid.cols() == 0 {
            return None;
        }
        let mut col = view.col.min(grid.cols() - 1);
        let line = grid.visible_row(row);
        if col > 0 && line.cell(col).flags.contains(Flags::WIDE_SPACER) {
            col -= 1;
        }
        let columns = usize::from(line.cell(col).columns());
        Some(Self {
            row,
            col,
            columns,
            shape: view.shape,
        })
    }

    pub fn covers(&self, row: usize, col: usize) -> bool {
        self.row == row && (self.col..self.col + self.columns).contains(&col)
    }

    pub fn fills_cell(&self, focused: bool) -> bool {
        focused && self.shape == CursorShape::Block
    }

    pub fn rect(&self, origin: Point, metrics: &CellMetrics) -> Rect {
        Rect::new(
            origin.x + self.col as f32 * metrics.width,
            origin.y + self.row as f32 * metrics.height,
            metrics.width * self.columns as f32,
            metrics.height,
        )
    }

    pub fn draw_fill(&self, scene: &mut Scene, theme: &Theme, cell: Rect) {
        scene.fill(cell, theme.accent, 0.0);
    }

    pub(super) fn draw_outline(&self, scene: &mut Scene, grid: &GridPaint, cell: Rect) {
        let theme = grid.theme;
        let stroke = bar_width(&grid.metrics);
        match self.shape {
            CursorShape::Block if !grid.paint.focused => {
                scene.border(
                    cell,
                    theme.accent,
                    0.0,
                    (stroke * HOLLOW_STROKE_RATIO).round().max(1.0),
                );
            }
            CursorShape::Block => {}
            CursorShape::Bar => {
                scene.fill(
                    Rect::new(cell.x, cell.y, stroke, cell.height),
                    theme.accent,
                    0.0,
                );
            }
            CursorShape::Underline => {
                scene.fill(
                    Rect::new(cell.x, cell.bottom() - stroke, cell.width, stroke),
                    theme.accent,
                    0.0,
                );
            }
        }
    }
}
