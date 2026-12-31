mod devices;
mod usage;

use std::path::{Path, PathBuf};
use std::time::Instant;

use super::found::{Found, busiest, heat, part, percent};
use super::parse::Times;
use super::sources::{self, Sources, text};
use super::{Reading, Stat, Wording};
use crate::files::home_dir;

pub struct Reader {
    root: PathBuf,
    sources: Sources,
    cores: Vec<Times>,
    whole: Times,
    own: Option<(u64, Instant)>,
    network: Option<([u64; 2], Instant)>,
    disk: Option<([u64; 2], Instant)>,
}

impl Reader {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            sources: Sources::find(root),
            cores: Vec::new(),
            whole: Times::default(),
            own: None,
            network: None,
            disk: None,
        }
    }

    pub fn read(&mut self, shown: &[Stat], words: &Wording, now: Instant) -> Vec<Reading> {
        let times = [Stat::Cpu, Stat::Cores];
        let wanted = shown.iter().any(|stat| times.contains(stat));
        let times = wanted.then(|| self.processor()).flatten();
        let list = shown.iter().filter_map(|&stat| {
            let found = match (stat, &times) {
                (Stat::Cpu, times) => times.as_ref().map(|(whole, _)| percent(words, *whole)),
                (Stat::Cores, times) => times.as_ref().map(|(_, cores)| busiest(words, cores)),
                _ => self.other(stat, words, now),
            }?;
            Some(Reading {
                stat,
                text: found.text,
                levels: found.levels,
                strain: found.strain,
            })
        });
        list.collect()
    }

    pub fn can_read(&mut self, stat: Stat, words: &Wording) -> bool {
        !self.read(&[stat], words, Instant::now()).is_empty()
    }

    fn other(&mut self, stat: Stat, words: &Wording, now: Instant) -> Option<Found> {
        match stat {
            Stat::Cpu | Stat::Cores => None,
            Stat::Frequency => self.frequency(words),
            Stat::CpuHeat => heat(self.sources.cpu_heat.as_deref()?, words),
            Stat::GpuHeat => heat(self.sources.gpu_heat.as_deref()?, words),
            Stat::Load => self.load(words),
            Stat::Memory => self.memory(["MemTotal", "MemAvailable"], words),
            Stat::Swap => self.memory(["SwapTotal", "SwapFree"], words),
            Stat::Gpu => self.gpu(words),
            Stat::GpuMemory => self.gpu_memory(words),
            Stat::Disk => {
                let [used, total] = sources::disk_space(&home_dir()?)?;
                part(words, used, total)
            }
            Stat::DiskTraffic => self.disk_traffic(words, now),
            Stat::Network => self.network(words, now),
            Stat::Battery => self.battery(words),
            Stat::Tasks => self.tasks(),
            Stat::Uptime => self.uptime(words),
            Stat::Trame => self.own(words, now),
        }
    }

    fn proc(&self, file: &str) -> Option<String> {
        text(&self.root.join("proc").join(file))
    }
}
