use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::Reader;
use crate::files::home_dir;
use crate::host::system::found::{Found, heat, part, percent, resting, traffic};
use crate::host::system::sources::{self, Card, Disk, cards, disk_space};
use crate::host::system::{Wording, parse, share};

const HERTZ: f64 = 1_000_000.0;

impl Reader {
    pub(super) fn frequency(&self, words: &Wording) -> Option<Found> {
        let [speed, top] = sources::frequencies(&self.root)?;
        Some(Found {
            levels: vec![share(speed, top)],
            ..Found::calm(format!("{} GHz", words.number(speed / HERTZ, 1)))
        })
    }

    pub(super) fn gpus(&mut self, words: &Wording, now: Instant) -> Vec<Found> {
        self.each_card(now, |card| {
            awake(card, words, || {
                Some(percent(words, share(card.busy()?, 100.0)))
            })
        })
    }

    pub(super) fn gpu_memories(&mut self, words: &Wording, now: Instant) -> Vec<Found> {
        self.each_card(now, |card| {
            awake(card, words, || {
                let [used, total] = card.memory()?;
                part(words, used, total)
            })
        })
    }

    pub(super) fn gpu_heats(&mut self, words: &Wording, now: Instant) -> Vec<Found> {
        self.each_card(now, |card| {
            let sensor = card.sensor.as_slice();
            (!sensor.is_empty())
                .then(|| awake(card, words, || heat(sensor, words)))
                .flatten()
        })
    }

    fn each_card(&mut self, now: Instant, read: impl Fn(&Card) -> Option<Found>) -> Vec<Found> {
        let find = |before| cards(&self.root, before);
        let list = self.sources.cards.look(now, find).iter();
        list.filter_map(|card| Some(read(card)?.of(&card.piece)))
            .collect()
    }

    pub(super) fn disks(&mut self, words: &Wording, now: Instant) -> Vec<Found> {
        let list = self.sources.disks(&self.root, now, None).iter();
        let mounted: Vec<&Disk> = list.filter(|disk| disk.mounted()).collect();
        if mounted.len() < 2 {
            let space = home_dir().and_then(|home| disk_space(&home));
            let found = space.and_then(|[used, total]| part(words, used, total));
            return found.into_iter().collect();
        }
        let found = mounted.into_iter().filter_map(|disk| {
            let [used, total] = disk.space()?;
            Some(part(words, used, total)?.of(&disk.piece))
        });
        found.collect()
    }

    pub(super) fn disk_traffics(&mut self, words: &Wording, now: Instant) -> Vec<Found> {
        let Some(counts) = self.proc("diskstats") else {
            return Vec::new();
        };
        let counts: HashMap<&str, [u64; 2]> = parse::disk_bytes(&counts).collect();
        let mut before = std::mem::take(&mut self.disks);
        let list = self.sources.disks(&self.root, now, Some(counts.len()));
        let mut found = Vec::new();
        for disk in list {
            let Some(bytes) = counts.get(&*disk.block) else {
                continue;
            };
            let mut sample = before.remove(&disk.block).flatten();
            found.push(traffic(&mut sample, *bytes, words, now).of(&disk.piece));
            self.disks.insert(disk.block.clone(), sample);
        }
        found
    }

    pub(super) fn network(&mut self, words: &Wording, now: Instant) -> Option<Found> {
        let routes = self.proc("net/route").unwrap_or_default();
        let only = parse::way_out(&routes);
        let bytes = parse::network_bytes(&self.proc("net/dev")?, only)?;
        Some(traffic(&mut self.network, bytes, words, now))
    }

    pub(super) fn tasks(&self) -> Option<Found> {
        let load = self.proc("loadavg")?;
        let (running, all) = load.split_whitespace().nth(3)?.split_once('/')?;
        let (running, all): (u64, u64) = (running.parse().ok()?, all.parse().ok()?);
        Some(Found::calm(format!("{running} / {all}")))
    }

    pub(super) fn uptime(&self, words: &Wording) -> Option<Found> {
        let uptime = self.proc("uptime")?;
        let seconds: f64 = uptime.split_whitespace().next()?.parse().ok()?;
        let time = Duration::try_from_secs_f64(seconds).ok()?;
        Some(Found::calm(words.lasting(time)))
    }
}

fn awake(card: &Card, words: &Wording, read: impl FnOnce() -> Option<Found>) -> Option<Found> {
    match card.asleep() {
        true => Some(resting(words)),
        false => read(),
    }
}
