use std::path::Path;
use std::time::Instant;

use super::Reader;
use crate::host::system::found::{Found, busiest, heat, percent};
use crate::host::system::parse::{self, Times};
use crate::host::system::sources::{Sockets, processor_sensors, sockets};
use crate::host::system::{Wording, share};

pub struct Load {
    whole: f32,
    cores: Vec<f32>,
    sockets: Vec<f32>,
}

impl Load {
    pub fn busiest(&self, words: &Wording) -> Found {
        busiest(words, &self.cores)
    }
}

impl Reader {
    pub(super) fn processor(&mut self) -> Option<Load> {
        let mut times = parse::processor_times(&self.proc("stat")?);
        if times.is_empty() {
            return None;
        }
        let cores = times.split_off(1);
        if self.cores.len() != cores.len() {
            self.cores.resize(cores.len(), Times::default());
            self.sockets = None;
        }
        let holders = known(&mut self.sockets, &self.root);
        let mut sums = vec![Times::default(); holders.pieces.len()];
        for (core, times) in &cores {
            if let Some(socket) = core.and_then(|core| holders.holding(core)) {
                sums[socket] = sums[socket].with(*times);
            }
        }
        self.in_sockets.resize(sums.len(), Times::default());
        let cores = cores.into_iter().map(|(_, times)| times);
        Some(Load {
            whole: spent(&mut self.whole, times[0].1),
            cores: all_spent(&mut self.cores, cores),
            sockets: all_spent(&mut self.in_sockets, sums),
        })
    }

    pub(super) fn processors(&mut self, load: &Load, words: &Wording) -> Vec<Found> {
        let holders = known(&mut self.sockets, &self.root);
        if !holders.several() {
            return vec![percent(words, load.whole)];
        }
        let loads = load.sockets.iter().zip(&holders.pieces);
        loads
            .map(|(load, piece)| percent(words, *load).of(piece))
            .collect()
    }

    pub(super) fn processor_heats(&mut self, words: &Wording, now: Instant) -> Vec<Found> {
        let holders = known(&mut self.sockets, &self.root);
        let find = |before| processor_sensors(&self.root, before, holders.several());
        let sensors = self.sources.sensors.look(now, find);
        if !holders.several() || sensors.len() < 2 {
            let first = sensors.get(..1).and_then(|first| heat(first, words));
            return first.into_iter().collect();
        }
        let each = sensors.len().div_ceil(holders.pieces.len());
        let heats = sensors.chunks(each).zip(&holders.pieces);
        heats
            .filter_map(|(sensors, piece)| Some(heat(sensors, words)?.of(piece)))
            .collect()
    }
}

fn known<'a>(before: &'a mut Option<Sockets>, root: &Path) -> &'a Sockets {
    before.get_or_insert_with(|| sockets(root))
}

fn all_spent(before: &mut [Times], now: impl IntoIterator<Item = Times>) -> Vec<f32> {
    let pairs = before.iter_mut().zip(now);
    pairs.map(|(old, new)| spent(old, new)).collect()
}

fn spent(before: &mut Times, now: Times) -> f32 {
    let old = std::mem::replace(before, now);
    let busy = now.busy.saturating_sub(old.busy);
    let total = now.total.saturating_sub(old.total);
    share(busy as f64, total as f64)
}
