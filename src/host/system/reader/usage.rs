use std::time::Instant;

use super::Reader;
use crate::host::system::found::{Found, UNKNOWN, part};
use crate::host::system::parse::{self, Times};
use crate::host::system::sources::{number, text};
use crate::host::system::{Strain, Wording, share};

const TICKS_A_SECOND: f64 = 100.0;

impl Reader {
    pub(super) fn processor(&mut self) -> Option<(f32, Vec<f32>)> {
        let mut times = parse::processor_times(&self.proc("stat")?);
        if times.is_empty() {
            return None;
        }
        let cores = times.split_off(1);
        self.cores.resize(cores.len(), Times::default());
        let whole = spent(&mut self.whole, times[0]);
        let before = self.cores.iter_mut().zip(cores);
        Some((whole, before.map(|(old, new)| spent(old, new)).collect()))
    }

    pub(super) fn load(&self, words: &Wording) -> Option<Found> {
        let load = self.proc("loadavg")?;
        let loads = load.split_whitespace().take(3);
        let loads: Vec<f64> = loads
            .filter_map(|load| load.parse().ok())
            .filter(|load: &f64| load.is_finite() && *load >= 0.0)
            .collect();
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let text: Vec<String> = loads.iter().map(|load| words.number(*load, 1)).collect();
        Some(Found::level(
            text.join("  "),
            share(*loads.first()?, cores as f64),
        ))
    }

    pub(super) fn memory(&self, [total, free]: [&str; 2], words: &Wording) -> Option<Found> {
        let meminfo = self.proc("meminfo")?;
        let line = |name| parse::memory_line(&meminfo, name);
        let (total, free) = (line(total)?, line(free)?);
        part(words, total.saturating_sub(free) as f64, total as f64)
    }

    pub(super) fn battery(&self, words: &Wording) -> Option<Found> {
        let battery = self.sources.battery.as_ref()?;
        let level = share(number(&battery.join("capacity"))?, 100.0);
        let filling = text(&battery.join("status")).as_deref() != Some("Discharging");
        let mark = if filling { "↑ " } else { "" };
        let strain = if filling { 0.0 } else { 1.0 - level };
        Some(Found {
            text: format!("{mark}{}", words.percent(level)),
            levels: vec![level],
            strain: Strain::of(strain),
        })
    }

    pub(super) fn own(&mut self, words: &Wording, now: Instant) -> Option<Found> {
        let ticks = parse::own_ticks(&self.proc("self/stat")?)?;
        let memory = parse::own_memory(&self.proc("self/smaps_rollup")?)?;
        let before = self.own.replace((ticks, now));
        let busy = before.map_or(UNKNOWN.to_owned(), |(old, then)| {
            let seconds = now.saturating_duration_since(then).as_secs_f64();
            let used = ticks.saturating_sub(old) as f64 / TICKS_A_SECOND;
            let share = if seconds > 0.0 { used / seconds } else { 0.0 };
            format!("{} %", words.number(share * 100.0, 1))
        });
        Some(Found::calm(format!(
            "{busy}  {}",
            words.bytes(memory as f64)
        )))
    }
}

fn spent(before: &mut Times, now: Times) -> f32 {
    let old = std::mem::replace(before, now);
    let busy = now.busy.saturating_sub(old.busy);
    let total = now.total.saturating_sub(old.total);
    share(busy as f64, total as f64)
}
