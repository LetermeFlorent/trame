use std::f32::consts::FRAC_1_SQRT_2;

use gtk::prelude::*;
use gtk::{graphene, gsk};
use trame::theme::Rgba;

use crate::gnome::view::metrics::curl_rise;
use crate::gnome::view::paint::Paint;
use crate::gnome::view::theme::rgba;

const CURL_MARGIN: f32 = 1.0;

pub fn curl(paint: &Paint, area: graphene::Rect, color: Rgba) {
    let m = paint.metrics;
    let height = 2.0 * curl_rise(m.width) + m.line;
    let (middle, top, tall) = curl_band(area.y() + m.curl, height);
    let cells = (area.width() / m.width).round().max(1.0) as usize;
    let stroke = gsk::Stroke::new(m.line);
    let color = rgba(color);
    let clip = graphene::Rect::new(area.x(), top, area.width(), tall);
    paint.snapshot.push_clip(&clip);
    for cell in 0..cells {
        let builder = gsk::PathBuilder::new();
        let [start, rise, half, fall, end] =
            wave(area.x() + cell as f32 * m.width, m.width, middle);
        builder.move_to(start.0, start.1);
        builder.conic_to(rise.0, rise.1, half.0, half.1, FRAC_1_SQRT_2);
        builder.conic_to(fall.0, fall.1, end.0, end.1, FRAC_1_SQRT_2);
        paint
            .snapshot
            .append_stroke(&builder.to_path(), &stroke, &color);
    }
    paint.snapshot.pop();
}

pub fn curl_band(top: f32, height: f32) -> (f32, f32, f32) {
    let whole = height.floor();
    (
        top + whole / 2.0 + CURL_MARGIN,
        (top - CURL_MARGIN).floor(),
        whole + 3.0 * CURL_MARGIN,
    )
}

pub fn wave(x: f32, width: f32, middle: f32) -> [(f32, f32); 5] {
    let quarter = width / 4.0;
    [
        (x, middle),
        (x + quarter, middle - quarter),
        (x + 2.0 * quarter, middle),
        (x + 3.0 * quarter, middle + quarter),
        (x + width, middle),
    ]
}

#[cfg(test)]
mod tests {
    use super::{curl_band, wave};
    use crate::gnome::view::metrics::curl_rise;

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
}
