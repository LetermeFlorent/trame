use crate::host::system::{Stat, Wording};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatStrings {
    pub shown: &'static str,
    pub names: [&'static str; Stat::COUNT],
    pub words: Wording,
}

pub const ENGLISH_STATS: StatStrings = StatStrings {
    shown: "Shown at the bottom left",
    names: [
        "CPU",
        "Cores",
        "Clock",
        "CPU heat",
        "Load",
        "RAM",
        "Swap",
        "GPU",
        "VRAM",
        "GPU heat",
        "Disk",
        "Disk traffic",
        "Network",
        "Battery",
        "Tasks",
        "Up for",
        "trame",
    ],
    words: Wording {
        decimal: '.',
        units: ["B", "KB", "MB", "GB", "TB"],
        day: "d",
        resting: "asleep",
    },
};

pub const FRENCH_STATS: StatStrings = StatStrings {
    shown: "Affiché en bas à gauche",
    names: [
        "CPU",
        "Cœurs",
        "Fréquence",
        "Temp. CPU",
        "Charge",
        "RAM",
        "Swap",
        "GPU",
        "VRAM",
        "Temp. GPU",
        "Disque",
        "Lecture disque",
        "Réseau",
        "Batterie",
        "Tâches",
        "Allumé depuis",
        "trame",
    ],
    words: Wording {
        decimal: ',',
        units: ["o", "Ko", "Mo", "Go", "To"],
        day: "j",
        resting: "en veille",
    },
};
