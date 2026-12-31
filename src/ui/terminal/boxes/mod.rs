mod arm;
mod blocks;
mod lines;
mod pen;
mod shapes;
mod table;

use super::Ink;
pub use pen::Pen;
use table::Special;

const HEAVY_WIDTH: f32 = 2.0;

pub fn is_drawn(ch: char) -> bool {
    matches!(u32::from(ch), 0x2500..=0x259F)
}

pub fn draw(pen: &mut impl Pen, ch: char, ink: Ink) -> bool {
    if blocks::draw_block(pen, ch, ink.rect, ink.color) {
        return true;
    }
    let Some(code) = table::line_code(ch) else {
        return false;
    };
    match table::special(ch) {
        Some(Special::Dashed(count)) => shapes::draw_dashes(pen, code, count, ink),
        Some(Special::Arc) => shapes::draw_arc(pen, code, ink),
        Some(Special::Diagonal { rising, falling }) => {
            shapes::draw_diagonals(pen, ink, rising, falling);
        }
        None => lines::draw_lines(pen, code, ink),
    }
    true
}
