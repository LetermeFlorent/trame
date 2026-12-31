use std::cmp::Reverse;
use std::fs;
use std::path::{Path, PathBuf};

const CPU_SENSORS: [&str; 5] = ["k10temp", "coretemp", "zenpower", "cpu_thermal", "acpitz"];
const FIRST_HEAT: &str = "temp1_input";

#[derive(Default)]
pub struct Sources {
    pub cpu_heat: Option<PathBuf>,
    pub gpu: Option<PathBuf>,
    pub gpu_heat: Option<PathBuf>,
    pub battery: Option<PathBuf>,
}

impl Sources {
    pub fn find(root: &Path) -> Self {
        let sensors = entries(&root.join("sys/class/hwmon"));
        let named = |name: &&str| {
            let heat = |sensor: &PathBuf| text(&sensor.join("name")).as_deref() == Some(*name);
            sensors.iter().find(|sensor| heat(sensor))
        };
        let gpu = graphics_card(root);
        let gpu_heat = gpu.as_ref().and_then(|gpu| {
            let sensors = entries(&gpu.join("hwmon")).into_iter();
            sensors
                .map(|sensor| sensor.join(FIRST_HEAT))
                .find(|heat| heat.exists())
        });
        let batteries = entries(&root.join("sys/class/power_supply"));
        Self {
            cpu_heat: CPU_SENSORS
                .iter()
                .find_map(named)
                .map(|sensor| sensor.join(FIRST_HEAT)),
            gpu,
            gpu_heat,
            battery: batteries.into_iter().find(|supply| is_battery(supply)),
        }
    }
}

fn graphics_card(root: &Path) -> Option<PathBuf> {
    let cards = entries(&root.join("sys/class/drm")).into_iter();
    let devices = cards.map(|card| card.join("device"));
    devices
        .filter(|device| device.join("gpu_busy_percent").exists())
        .min_by_key(|device| {
            let memory = number(&device.join("mem_info_vram_total"));
            Reverse(memory.unwrap_or_default() as u64)
        })
}

fn is_battery(supply: &Path) -> bool {
    text(&supply.join("type")).as_deref() == Some("Battery")
        && text(&supply.join("scope")).as_deref() != Some("Device")
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    let Ok(found) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = found.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    paths
}

pub fn text(file: &Path) -> Option<String> {
    let text = fs::read_to_string(file).ok()?;
    Some(text.trim().to_owned())
}

pub fn number(file: &Path) -> Option<f64> {
    let number: f64 = text(file)?.parse().ok()?;
    (number.is_finite() && number >= 0.0).then_some(number)
}

pub fn frequencies(root: &Path) -> Option<[f64; 2]> {
    let cores = entries(&root.join("sys/devices/system/cpu")).into_iter();
    let cores = cores.map(|core| core.join("cpufreq"));
    let speeds: Vec<f64> = cores
        .filter_map(|core| number(&core.join("scaling_cur_freq")))
        .collect();
    let top = number(&root.join("sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq"))?;
    let fastest = speeds.into_iter().reduce(f64::max)?;
    Some([fastest, top])
}

#[cfg(unix)]
pub fn disk_space(folder: &Path) -> Option<[f64; 2]> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let folder = CString::new(folder.as_os_str().as_bytes()).ok()?;
    let mut found = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe { libc::statvfs(folder.as_ptr(), found.as_mut_ptr()) } != 0 {
        return None;
    }
    let found = unsafe { found.assume_init() };
    let block = found.f_frsize as f64;
    let used = found.f_blocks.saturating_sub(found.f_bfree) as f64 * block;
    let free = found.f_bavail as f64 * block;
    (used + free > 0.0).then_some([used, used + free])
}

#[cfg(not(unix))]
pub fn disk_space(_: &Path) -> Option<[f64; 2]> {
    None
}
