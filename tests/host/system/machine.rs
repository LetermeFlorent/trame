use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::time::Instant;

use trame::host::system::{Reader, Reading, Stat};

use super::WORDS;
use super::tree::put;
use crate::scratch::Scratch;

pub const GIB: u64 = 1 << 30;

pub struct Card<'a> {
    pub slot: &'a str,
    pub busy: &'a str,
    pub memory: u64,
}

pub fn link(scratch: &Scratch, from: &str, to: &str) {
    let from = scratch.path().join(from);
    fs::create_dir_all(from.parent().expect("a folder")).expect("creates the folder");
    symlink(scratch.path().join(to), from).expect("links");
}

pub fn device(slot: &str) -> String {
    format!("sys/devices/pci0000:00/0000:{slot}")
}

pub fn plug(scratch: &Scratch, index: usize, card: &Card) {
    let folder = device(card.slot);
    let write = |file: &str, text: &str| put(scratch, &format!("{folder}/{file}"), text.as_bytes());
    write("gpu_busy_percent", card.busy);
    write("mem_info_vram_total", &card.memory.to_string());
    write("mem_info_vram_used", &(card.memory / 4).to_string());
    write("power/runtime_status", "active\n");
    write("hwmon/hwmon3/temp1_input", "50000\n");
    write("vendor", "0x1002\n");
    write("device", "0x7590\n");
    write("revision", "0xc0\n");
    let render = 128 + index;
    for name in [format!("card{index}"), format!("renderD{render}")] {
        link(scratch, &format!("sys/class/drm/{name}/device"), &folder);
    }
    let screen = format!("sys/class/drm/card{index}-DP-1/status");
    put(scratch, &screen, b"connected\n");
}

pub fn unplug(scratch: &Scratch, index: usize, slot: &str) {
    for name in [format!("card{index}"), format!("renderD{}", 128 + index)] {
        let folder = scratch.path().join("sys/class/drm").join(name);
        fs::remove_dir_all(folder).expect("removes the link");
    }
    fs::remove_dir_all(scratch.path().join(device(slot))).expect("removes the card");
}

pub fn look(scratch: &Scratch, stat: Stat) -> Vec<Reading> {
    Reader::new(scratch.path()).read(&[stat], &WORDS, Instant::now())
}

pub fn texts(readings: &[Reading]) -> Vec<(usize, &str)> {
    let number = |reading: &Reading| reading.piece.as_ref().map_or(0, |piece| piece.number);
    let text = readings.iter().map(|r| (number(r), &*r.text));
    text.collect()
}

pub fn names(readings: &[Reading]) -> Vec<&str> {
    let pieces = readings.iter().filter_map(|r| r.piece.as_ref());
    pieces.map(|piece| &*piece.name).collect()
}

pub fn processor(scratch: &Scratch, packages: &[&str]) {
    for (core, package) in packages.iter().enumerate() {
        let file = format!("sys/devices/system/cpu/cpu{core}/topology/physical_package_id");
        put(scratch, &file, package.as_bytes());
    }
}

pub fn times(busy: &[u64]) -> String {
    let whole: u64 = busy.iter().sum();
    let total = 100 * busy.len() as u64;
    let mut text = format!("cpu  {whole} 0 0 {} 0 0 0 0 0 0\n", total - whole);
    for (core, busy) in busy.iter().enumerate() {
        text += &format!("cpu{core} {busy} 0 0 {} 0 0 0 0 0 0\n", 100 - busy);
    }
    text + "intr 5\n"
}

pub fn disk(scratch: &Scratch, name: &str, slot: &str, model: &str, parts: &[&str]) {
    let folder = format!("{}/block/{name}", device(slot));
    put(scratch, &format!("{folder}/device/model"), model.as_bytes());
    put(scratch, &format!("{folder}/size"), b"4096\n");
    for part in parts {
        put(scratch, &format!("{folder}/{part}/partition"), b"1\n");
    }
    link(scratch, &format!("sys/block/{name}"), &folder);
}

pub fn folder(scratch: &Scratch, path: &str) -> PathBuf {
    let folder = scratch.path().join(path);
    fs::create_dir_all(&folder).expect("creates the folder");
    folder
}
