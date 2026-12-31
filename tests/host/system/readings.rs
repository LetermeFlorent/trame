use std::fs;
use std::time::{Duration, Instant};

use trame::host::system::{Reader, Reading, Stat, Strain};

use super::WORDS;
use super::tree::{FILES, planted, put};
use crate::scratch::Scratch;

const LATER: Duration = Duration::from_secs(2);

fn read(reader: &mut Reader, stat: Stat, now: Instant) -> Reading {
    let mut found = reader.read(&[stat], &WORDS, now);
    assert_eq!(found.len(), 1, "{stat:?}");
    found.remove(0)
}

#[test]
fn every_figure_is_read_from_the_system() {
    let scratch = planted("system-figures");
    let now = Instant::now();
    let read = |stat| read(&mut Reader::new(scratch.path()), stat, now);
    for (stat, text, level) in [
        (Stat::Cpu, "20 %", Some(0.2)),
        (Stat::Cores, "20 %", Some(0.2)),
        (Stat::Frequency, "3,2 GHz", Some(0.5)),
        (Stat::CpuHeat, "62 °C", Some(0.615)),
        (Stat::Load, "1,5  2,2  3,0", None),
        (Stat::Memory, "6,0 / 8,0 Go", Some(0.75)),
        (Stat::Swap, "0 / 4,0 Go", Some(0.0)),
        (Stat::Gpu, "80 %", Some(0.8)),
        (Stat::GpuMemory, "4,0 / 16 Go", Some(0.25)),
        (Stat::GpuHeat, "50 °C", Some(0.5)),
        (Stat::Battery, "20 %", Some(0.2)),
        (Stat::Tasks, "4 / 1200", None),
        (Stat::Uptime, "1 j 2 h", None),
    ] {
        let reading = read(stat);
        assert_eq!(reading.text, text, "{stat:?}");
        if let Some(level) = level {
            assert!((reading.levels[0] - level).abs() < 0.001, "{reading:?}");
        }
    }
    let used = [Stat::Memory, Stat::Gpu, Stat::Battery, Stat::Swap];
    let strains = used.map(|stat| read(stat).strain);
    let [memory, gpu, battery, swap] = strains;
    assert_eq!([memory, gpu, battery], [Strain::High; 3]);
    assert_eq!(swap, Strain::Calm);
}

#[test]
fn speeds_come_from_two_looks_and_never_go_below_zero() {
    let scratch = planted("system-speeds");
    let mut reader = Reader::new(scratch.path());
    let start = Instant::now();
    let moving = [Stat::Network, Stat::DiskTraffic, Stat::Trame, Stat::Cpu];
    let first = reader.read(&moving, &WORDS, start);
    assert_eq!([&*first[0].text, &*first[1].text], ["–", "–"]);
    assert_eq!(first[2].text, "–  50 Mo");

    let dev = b"h\nh\n eth0: 5096 0 0 0 0 0 0 0 500 0\n tun0: 900000 0 0 0 0 0 0 0 7 0\n";
    put(&scratch, "proc/net/dev", dev);
    let disk = b"259 0 nvme0n1 1 0 10 0 1 0 8212 0 0 0 0\n";
    put(&scratch, "proc/diskstats", disk);
    let own = b"7 (tra me) S 1 1 1 0 0 0 0 0 0 0 35 25 0 0\n";
    put(&scratch, "proc/self/stat", own);
    let stat = b"cpu  190 0 100 810 0 0 0 0\ncpu0 140 0 50 410 0 0 0 0\n";
    put(&scratch, "proc/stat", stat);
    let second = reader.read(&moving, &WORDS, start + LATER);
    let texts: Vec<&str> = second.iter().map(|reading| &*reading.text).collect();
    let speeds = ["↓ 2,0 Ko  ↑ 0 o", "↓ 0 o  ↑ 2,0 Mo", "5,0 %  50 Mo", "90 %"];
    assert_eq!(texts, speeds);
    assert_eq!(second[3].strain, Strain::Full);

    for (file, text) in FILES {
        put(&scratch, file, text.as_bytes());
    }
    for now in [start + LATER * 2, start + LATER * 2, start] {
        let back = reader.read(&moving, &WORDS, now);
        assert_eq!(back[0].text, "↓ 0 o  ↑ 0 o");
        assert_eq!(back[3].levels, [0.0]);
    }
}

#[test]
fn what_this_computer_lacks_is_left_out() {
    let empty = Scratch::new("system-empty");
    let mut reader = Reader::new(empty.path());
    let found = reader.read(&Stat::ALL, &WORDS, Instant::now());
    assert!(found.iter().all(|reading| reading.stat == Stat::Disk));
    assert!(!reader.can_read(Stat::Battery, &WORDS));

    let scratch = planted("system-lost");
    let mut reader = Reader::new(scratch.path());
    assert!(reader.can_read(Stat::GpuHeat, &WORDS));
    fs::remove_dir_all(scratch.path().join("sys")).expect("removes the sensors");
    assert!(!reader.can_read(Stat::GpuHeat, &WORDS));
    assert!(reader.can_read(Stat::Memory, &WORDS));
}

#[test]
fn figures_come_in_the_chosen_order() {
    let scratch = planted("system-order");
    let mut reader = Reader::new(scratch.path());
    let wanted = [Stat::Swap, Stat::Cpu, Stat::Tasks, Stat::Memory];
    let found = reader.read(&wanted, &WORDS, Instant::now());
    let order: Vec<Stat> = found.iter().map(|reading| reading.stat).collect();
    assert_eq!(order, wanted);
    assert!(reader.read(&[], &WORDS, Instant::now()).is_empty());
}
