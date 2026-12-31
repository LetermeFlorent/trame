use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stat {
    Cpu,
    Cores,
    Frequency,
    CpuHeat,
    Load,
    Memory,
    Swap,
    Gpu,
    GpuMemory,
    GpuHeat,
    Disk,
    DiskTraffic,
    Network,
    Battery,
    Tasks,
    Uptime,
    Trame,
}

impl Stat {
    pub const COUNT: usize = 17;

    pub const ALL: [Self; Self::COUNT] = [
        Self::Cpu,
        Self::Cores,
        Self::Frequency,
        Self::CpuHeat,
        Self::Load,
        Self::Memory,
        Self::Swap,
        Self::Gpu,
        Self::GpuMemory,
        Self::GpuHeat,
        Self::Disk,
        Self::DiskTraffic,
        Self::Network,
        Self::Battery,
        Self::Tasks,
        Self::Uptime,
        Self::Trame,
    ];

    const NAMES: [&str; Self::COUNT] = [
        "cpu",
        "cores",
        "frequency",
        "cpu_heat",
        "load",
        "memory",
        "swap",
        "gpu",
        "gpu_memory",
        "gpu_heat",
        "disk",
        "disk_traffic",
        "network",
        "battery",
        "tasks",
        "uptime",
        "trame",
    ];

    fn named(name: &str) -> Option<Self> {
        let index = Self::NAMES.iter().position(|known| *known == name)?;
        Some(Self::ALL[index])
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<String>", into = "Vec<String>")]
pub struct Shown(Vec<Stat>);

impl Shown {
    pub fn of(stats: impl IntoIterator<Item = Stat>) -> Self {
        let mut list = Vec::new();
        for stat in stats {
            if !list.contains(&stat) {
                list.push(stat);
            }
        }
        Self(list)
    }

    pub fn list(&self) -> &[Stat] {
        &self.0
    }

    pub fn has(&self, stat: Stat) -> bool {
        self.0.contains(&stat)
    }

    pub fn flip(&mut self, stat: Stat) {
        match self.has(stat) {
            true => self.0.retain(|kept| *kept != stat),
            false => self.0.push(stat),
        }
    }

    pub fn carry(&mut self, stat: Stat, beside: Stat, below: bool) {
        if stat == beside || !self.has(stat) || !self.has(beside) {
            return;
        }
        self.0.retain(|kept| *kept != stat);
        if let Some(at) = self.0.iter().position(|kept| *kept == beside) {
            self.0.insert(at + usize::from(below), stat);
        }
    }
}

impl Default for Shown {
    fn default() -> Self {
        Self::of([
            Stat::Cpu,
            Stat::Memory,
            Stat::Swap,
            Stat::Gpu,
            Stat::Disk,
            Stat::Network,
        ])
    }
}

impl From<Vec<String>> for Shown {
    fn from(names: Vec<String>) -> Self {
        Self::of(names.iter().filter_map(|name| Stat::named(name)))
    }
}

impl From<Shown> for Vec<String> {
    fn from(shown: Shown) -> Self {
        let name = |stat: Stat| Stat::NAMES[stat as usize].to_owned();
        shown.0.into_iter().map(name).collect()
    }
}
