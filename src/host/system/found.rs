use std::path::Path;
use std::time::Instant;

use super::sources::number;
use super::{Strain, Wording, share};

const HOTTEST: f64 = 100.0;
const MILLI: f64 = 1000.0;
pub const UNKNOWN: &str = "–";

pub struct Found {
    pub text: String,
    pub levels: Vec<f32>,
    pub strain: Strain,
}

impl Found {
    pub fn calm(text: String) -> Self {
        Self {
            text,
            levels: Vec::new(),
            strain: Strain::Calm,
        }
    }

    pub fn level(text: String, level: f32) -> Self {
        Self {
            text,
            levels: vec![level],
            strain: Strain::of(level),
        }
    }
}

pub fn percent(words: &Wording, level: f32) -> Found {
    Found::level(words.percent(level), level)
}

pub fn busiest(words: &Wording, cores: &[f32]) -> Found {
    let top = cores.iter().copied().fold(0.0, f32::max);
    Found {
        levels: cores.to_vec(),
        ..Found::calm(words.percent(top))
    }
}

pub fn part(words: &Wording, used: f64, total: f64) -> Option<Found> {
    let text = words.part_of(used, total);
    (total > 0.0).then(|| Found::level(text, share(used, total)))
}

pub fn heat(sensor: &Path, words: &Wording) -> Option<Found> {
    let degrees = number(sensor)? / MILLI;
    let text = format!("{} °C", words.number(degrees, 0));
    Some(Found::level(text, share(degrees, HOTTEST)))
}

pub fn traffic(
    before: &mut Option<([u64; 2], Instant)>,
    bytes: [u64; 2],
    words: &Wording,
    now: Instant,
) -> Found {
    let speed = before.replace((bytes, now)).map(|(old, then)| {
        let seconds = now.saturating_duration_since(then).as_secs_f64();
        let rate = |index: usize| {
            let moved = bytes[index].saturating_sub(old[index]) as f64;
            if seconds > 0.0 { moved / seconds } else { 0.0 }
        };
        [rate(0), rate(1)]
    });
    Found::calm(speed.map_or(UNKNOWN.to_owned(), |speed| words.traffic(speed)))
}
