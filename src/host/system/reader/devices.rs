use std::time::{Duration, Instant};

use super::Reader;
use crate::host::system::found::{Found, part, percent, traffic};
use crate::host::system::sources::{self, number};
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

    pub(super) fn gpu(&self, words: &Wording) -> Option<Found> {
        let busy = number(&self.sources.gpu.as_ref()?.join("gpu_busy_percent"))?;
        Some(percent(words, share(busy, 100.0)))
    }

    pub(super) fn gpu_memory(&self, words: &Wording) -> Option<Found> {
        let card = self.sources.gpu.as_ref()?;
        let used = number(&card.join("mem_info_vram_used"))?;
        let total = number(&card.join("mem_info_vram_total"))?;
        part(words, used, total)
    }

    pub(super) fn disk_traffic(&mut self, words: &Wording, now: Instant) -> Option<Found> {
        let disks = self.root.join("sys/block");
        let real = |name: &str| disks.join(name).join("device").exists();
        let bytes = parse::disk_bytes(&self.proc("diskstats")?, real)?;
        Some(traffic(&mut self.disk, bytes, words, now))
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
