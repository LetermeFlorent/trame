mod amounts;
mod found;
mod parse;
mod pieces;
mod reader;
mod shown;
mod sources;

pub use amounts::Wording;
pub use pieces::Piece;
pub use reader::Reader;
pub use shown::{Shown, Stat};

const HIGH: f32 = 0.75;
const FULL: f32 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strain {
    Calm,
    High,
    Full,
}

impl Strain {
    pub fn of(level: f32) -> Self {
        match level {
            level if level >= FULL => Self::Full,
            level if level >= HIGH => Self::High,
            _ => Self::Calm,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub stat: Stat,
    pub piece: Option<Piece>,
    pub text: String,
    pub levels: Vec<f32>,
    pub strain: Strain,
}

fn share(part: f64, whole: f64) -> f32 {
    let share = part / whole;
    match share.is_finite() {
        true => share.clamp(0.0, 1.0) as f32,
        false => 0.0,
    }
}
