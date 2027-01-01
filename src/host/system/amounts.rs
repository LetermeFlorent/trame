use std::time::Duration;

const STEP: f64 = 1024.0;
const WHOLE_FROM: f64 = 10.0;
const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wording {
    pub decimal: char,
    pub units: [&'static str; 5],
    pub day: &'static str,
    pub resting: &'static str,
}

impl Wording {
    pub(super) fn percent(&self, level: f32) -> String {
        format!("{:.0} %", level * 100.0)
    }

    pub(super) fn number(&self, value: f64, digits: usize) -> String {
        let text = format!("{value:.digits$}");
        text.replace('.', &self.decimal.to_string())
    }

    pub(super) fn bytes(&self, bytes: f64) -> String {
        let (value, unit) = self.scaled(bytes);
        format!("{} {unit}", self.short(value))
    }

    pub(super) fn part_of(&self, part: f64, whole: f64) -> String {
        let (total, unit) = self.scaled(whole);
        let part = part * total / whole.max(1.0);
        format!("{} / {} {unit}", self.short(part), self.short(total))
    }

    pub(super) fn traffic(&self, [inward, outward]: [f64; 2]) -> String {
        format!("↓ {}  ↑ {}", self.bytes(inward), self.bytes(outward))
    }

    pub(super) fn lasting(&self, time: Duration) -> String {
        let seconds = time.as_secs();
        let (days, hours) = (seconds / DAY, seconds % DAY / HOUR);
        let minutes = seconds % HOUR / MINUTE;
        match days {
            0 => format!("{hours} h {minutes:02}"),
            _ => format!("{days} {} {hours} h", self.day),
        }
    }

    fn short(&self, value: f64) -> String {
        let whole = value >= WHOLE_FROM || value == 0.0;
        self.number(value, if whole { 0 } else { 1 })
    }

    fn scaled(&self, bytes: f64) -> (f64, &'static str) {
        let mut value = bytes.max(0.0);
        let mut unit = 0;
        while value >= STEP && unit + 1 < self.units.len() {
            value /= STEP;
            unit += 1;
        }
        (value, self.units[unit])
    }
}
