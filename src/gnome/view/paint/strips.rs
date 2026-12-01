use gtk::graphene;
use trame::geometry::Rect;
use trame::term::Cell;

const FIT_SLACK: f32 = 0.5;

pub struct RowCells<'a> {
    pub row: isize,
    pub y: f32,
    pub cells: &'a [Cell],
}

pub fn image_strips(rows: &[RowCells], id: u32, cell_size: (f32, f32)) -> Vec<Rect> {
    let mut strips: Vec<Rect> = Vec::new();
    let mut prev_row: Option<isize> = None;
    let mut prev_start = 0usize;
    for row in rows {
        let row_start = strips.len();
        push_row_strips(&mut strips, row, id, cell_size);
        if strips.len() == row_start + 1
            && prev_row == Some(row.row - 1)
            && row_start - prev_start == 1
        {
            let last = strips[row_start];
            let prev = &mut strips[prev_start];
            if prev.x == last.x && prev.width == last.width {
                prev.height = last.bottom() - prev.y;
                strips.pop();
                prev_row = Some(row.row);
                continue;
            }
        }
        prev_row = (strips.len() > row_start).then_some(row.row);
        prev_start = row_start;
    }
    strips
}

fn push_row_strips(strips: &mut Vec<Rect>, row: &RowCells, id: u32, cell_size: (f32, f32)) {
    let mut start: Option<usize> = None;
    for (col, cell) in row.cells.iter().enumerate() {
        match (start, cell.image_id() == Some(id)) {
            (None, true) => start = Some(col),
            (Some(first), false) => {
                strips.push(span_rect(row.y, first, col, cell_size));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(first) = start {
        strips.push(span_rect(row.y, first, row.cells.len(), cell_size));
    }
}

fn span_rect(y: f32, start: usize, end: usize, cell_size: (f32, f32)) -> Rect {
    Rect::new(
        start as f32 * cell_size.0,
        y,
        (end - start) as f32 * cell_size.0,
        cell_size.1,
    )
}

pub fn strips_bounds(strips: &[Rect]) -> Rect {
    strips
        .iter()
        .copied()
        .reduce(|acc, rect| acc.union(rect))
        .unwrap_or_default()
}

pub fn to_graphene(rect: Rect) -> graphene::Rect {
    graphene::Rect::new(rect.x, rect.y, rect.width, rect.height)
}

pub fn fit_scale(size: (f32, f32), room: (f32, f32)) -> f32 {
    if size.0 <= room.0 + FIT_SLACK && size.1 <= room.1 + FIT_SLACK {
        return 1.0;
    }
    (room.0 / size.0.max(1.0))
        .min(room.1 / size.1.max(1.0))
        .min(1.0)
}

#[cfg(test)]
mod tests {
    use super::fit_scale;
    use gtk::pango;
    use trame::term::Flags;

    use crate::gnome::view::metrics::curl_rise;
    use crate::gnome::view::paint::style::{curl_band, underline_kind, wave};

    #[test]
    fn glyphs_wider_or_taller_than_their_cells_shrink_to_fit() {
        assert_eq!(fit_scale((8.0, 16.0), (8.0, 17.0)), 1.0);
        assert_eq!(fit_scale((20.0, 16.0), (16.0, 17.0)), 0.8);
        assert_eq!(fit_scale((10.0, 34.0), (16.0, 17.0)), 0.5);
    }

    #[test]
    fn curly_underline_bends_like_vte_arcs() {
        let [start, rise, half, fall, end] = wave(10.0, 8.0, 20.0);
        assert_eq!(
            (start, half, end),
            ((10.0, 20.0), (14.0, 20.0), (18.0, 20.0))
        );
        let weight = std::f32::consts::FRAC_1_SQRT_2;
        let top = (start.1 + 2.0 * weight * rise.1 + half.1) / (2.0 + 2.0 * weight);
        let bottom = (half.1 + 2.0 * weight * fall.1 + end.1) / (2.0 + 2.0 * weight);
        assert!((20.0 - top - curl_rise(8.0)).abs() < 1e-4);
        assert!((bottom - 20.0 - curl_rise(8.0)).abs() < 1e-4);
        assert_eq!(
            curl_band(103.0, 2.0 * curl_rise(9.0) + 1.0),
            (105.0, 102.0, 5.0)
        );
    }

    #[test]
    fn hidden_cells_draw_no_underline() {
        let mut hidden = Flags::HIDDEN;
        hidden.insert(Flags::CURLY_UNDERLINE);
        assert_eq!(underline_kind(hidden, true), pango::Underline::None);
        assert_eq!(
            underline_kind(Flags::CURLY_UNDERLINE, false),
            pango::Underline::Error
        );
    }
}
