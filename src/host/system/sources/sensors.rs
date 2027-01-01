use std::path::{Path, PathBuf};

use super::{entries, real, text};

const KINDS: [&str; 5] = ["k10temp", "coretemp", "zenpower", "cpu_thermal", "acpitz"];
const HEAT: &str = "temp1_input";

pub fn processor_sensors(root: &Path, before: Vec<PathBuf>, several: bool) -> Vec<PathBuf> {
    if !before.is_empty() && before.iter().all(|sensor| sensor.exists()) {
        return before;
    }
    let sensors = entries(&root.join("sys/class/hwmon"));
    let named = sensors
        .iter()
        .map(|sensor| (sensor, text(&sensor.join("name"))));
    let named: Vec<(&PathBuf, Option<String>)> = named.collect();
    let of_kind = |kind: &str| -> Vec<PathBuf> {
        let same = named
            .iter()
            .filter(|(_, name)| name.as_deref() == Some(kind));
        same.map(|(sensor, _)| sensor.join(HEAT)).collect()
    };
    let kinds = KINDS.into_iter().map(of_kind);
    let found = kinds.into_iter().find(|found| !found.is_empty());
    let mut found = found.unwrap_or_default();
    if several {
        found.sort_by_cached_key(|sensor| real(sensor.with_file_name("device")));
    }
    found
}
