use std::fs;

use crate::scratch::Scratch;

pub const FILES: [(&str, &str); 24] = [
    (
        "proc/stat",
        "cpu  100 0 100 800 0 0 0 0 0 0\ncpu0 50 0 50 400 0 0 0 0\ncpu1 50 0 50 400 0 0 0 0\nintr 5\n",
    ),
    (
        "proc/meminfo",
        "MemTotal: 8388608 kB\nMemFree: 10 kB\nMemAvailable: 2097152 kB\nSwapTotal: 4194304 kB\nSwapFree: 4194304 kB\n",
    ),
    ("proc/loadavg", "1.50 2.25 3.00 4/1200 999\n"),
    ("proc/uptime", "93784.5 100.0\n"),
    (
        "proc/net/route",
        "Iface Destination Gateway\neth0 00000000 0101A8C0\neth0 0001A8C0 00000000\n",
    ),
    (
        "proc/net/dev",
        "Inter-| Receive\n face |bytes\n lo: 9 0 0 0 0 0 0 0 9 0\n eth0: 1000 0 0 0 0 0 0 0 500 0\n tun0: 7 0 0 0 0 0 0 0 7 0\n",
    ),
    (
        "proc/diskstats",
        "259 0 nvme0n1 1 0 10 0 1 0 20 0 0 0 0\n259 1 nvme0n1p1 1 0 99 0 1 0 99 0 0 0 0\n",
    ),
    (
        "proc/self/stat",
        "7 (tra me) S 1 1 1 0 0 0 0 0 0 0 30 20 0 0\n",
    ),
    (
        "proc/self/smaps_rollup",
        "00-ff ---p 0 0:0 0 [rollup]\nRss: 90 kB\nPss: 51200 kB\n",
    ),
    ("sys/block/nvme0n1/device/model", "disk\n"),
    ("sys/class/hwmon/hwmon0/name", "nvme\n"),
    ("sys/class/hwmon/hwmon0/temp1_input", "99000\n"),
    ("sys/class/hwmon/hwmon1/name", "k10temp\n"),
    ("sys/class/hwmon/hwmon1/temp1_input", "61500\n"),
    ("sys/class/drm/card0/device/gpu_busy_percent", "3\n"),
    (
        "sys/class/drm/card0/device/mem_info_vram_total",
        "1073741824\n",
    ),
    ("sys/class/drm/card1/device/gpu_busy_percent", "80\n"),
    (
        "sys/class/drm/card1/device/mem_info_vram_total",
        "17179869184\n",
    ),
    (
        "sys/class/drm/card1/device/mem_info_vram_used",
        "4294967296\n",
    ),
    (
        "sys/class/drm/card1/device/hwmon/hwmon9/temp1_input",
        "50000\n",
    ),
    ("sys/class/power_supply/BAT0/type", "Battery\n"),
    ("sys/class/power_supply/BAT0/capacity", "20\n"),
    ("sys/class/power_supply/BAT0/status", "Discharging\n"),
    (
        "sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq",
        "3200000\n",
    ),
];

pub fn put(scratch: &Scratch, file: &str, text: &[u8]) {
    let path = scratch.path().join(file);
    fs::create_dir_all(path.parent().expect("a folder")).expect("creates the folder");
    fs::write(path, text).expect("writes the file");
}

pub fn planted(name: &str) -> Scratch {
    let scratch = Scratch::new(name);
    for (file, text) in FILES {
        put(&scratch, file, text.as_bytes());
    }
    let top = "sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq";
    put(&scratch, top, b"6400000\n");
    scratch
}
