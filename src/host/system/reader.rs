mod devices;
mod processor;
mod usage;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::found::{Found, Sample};
use super::parse::Times;
use super::sources::{Sockets, Sources, text};
use super::{Reading, Stat, Wording};

pub struct Reader {
    root: PathBuf,
    sources: Sources,
    sockets: Option<Sockets>,
    in_sockets: Vec<Times>,
    cores: Vec<Times>,
    whole: Times,
    own: Option<(u64, Instant)>,
    network: Option<Sample>,
    disks: HashMap<String, Option<Sample>>,
}

impl Reader {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            sources: Sources::default(),
            sockets: None,
            in_sockets: Vec::new(),
            cores: Vec::new(),
            whole: Times::default(),
            own: None,
            network: None,
            disks: HashMap::new(),
        }
    }

    pub fn read(&mut self, shown: &[Stat], words: &Wording, now: Instant) -> Vec<Reading> {
        let times = [Stat::Cpu, Stat::Cores];
        let wanted = shown.iter().any(|stat| times.contains(stat));
        let load = wanted.then(|| self.processor()).flatten();
        let mut list = Vec::new();
        for &stat in shown {
            let found = match (stat, &load) {
                (Stat::Cpu, Some(load)) => self.processors(load, words),
                (Stat::Cores, Some(load)) => vec![load.busiest(words)],
                _ => self.other(stat, words, now),
            };
            list.extend(found.into_iter().map(|found| Reading {
                stat,
                piece: found.piece,
                text: found.text,
                levels: found.levels,
                strain: found.strain,
            }));
        }
        list
    }

    pub fn can_read(&mut self, stat: Stat, words: &Wording) -> bool {
        !self.read(&[stat], words, Instant::now()).is_empty()
    }

    fn other(&mut self, stat: Stat, words: &Wording, now: Instant) -> Vec<Found> {
        match stat {
            Stat::CpuHeat => self.processor_heats(words, now),
            Stat::Gpu => self.gpus(words, now),
            Stat::GpuMemory => self.gpu_memories(words, now),
            Stat::GpuHeat => self.gpu_heats(words, now),
            Stat::Disk => self.disks(words, now),
            Stat::DiskTraffic => self.disk_traffics(words, now),
            Stat::Battery => self.batteries(words, now),
            _ => self.single(stat, words, now).into_iter().collect(),
        }
    }

    fn single(&mut self, stat: Stat, words: &Wording, now: Instant) -> Option<Found> {
        match stat {
            Stat::Frequency => self.frequency(words),
            Stat::Load => self.load(words),
            Stat::Memory => self.memory(["MemTotal", "MemAvailable"], words),
            Stat::Swap => self.memory(["SwapTotal", "SwapFree"], words),
            Stat::Network => self.network(words, now),
            Stat::Tasks => self.tasks(),
            Stat::Uptime => self.uptime(words),
            Stat::Trame => self.own(words, now),
            _ => None,
        }
    }

    fn proc(&self, file: &str) -> Option<String> {
        text(&self.root.join("proc").join(file))
    }
}
