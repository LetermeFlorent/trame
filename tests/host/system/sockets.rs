use std::time::{Duration, Instant};

use trame::host::system::{Reader, Stat};

use super::WORDS;
use super::machine::{link, look, names, processor, texts, times};
use super::tree::put;
use crate::random::Random;
use crate::scratch::Scratch;

const ROUNDS: usize = 300;
const LATER: Duration = Duration::from_secs(2);

fn heats(scratch: &Scratch, kind: &str, degrees: &[u64]) {
    for (index, degrees) in degrees.iter().enumerate() {
        let sensor = format!("sys/class/hwmon/hwmon{}", degrees_place(index));
        put(scratch, &format!("{sensor}/name"), kind.as_bytes());
        let heat = (degrees * 1000).to_string();
        put(scratch, &format!("{sensor}/temp1_input"), heat.as_bytes());
        let chip = format!("sys/devices/platform/{kind}.{index}");
        put(scratch, &format!("{chip}/name"), b"chip\n");
        link(scratch, &format!("{sensor}/device"), &chip);
    }
}

fn degrees_place(index: usize) -> usize {
    9 - index
}

#[test]
fn each_processor_has_its_own_load_and_heat() {
    let scratch = Scratch::new("sockets-two");
    processor(&scratch, &["0", "1", "0", "1"]);
    put(&scratch, "proc/stat", times(&[10, 60, 30, 80]).as_bytes());
    heats(&scratch, "coretemp", &[40, 70]);
    assert_eq!(
        texts(&look(&scratch, Stat::Cpu)),
        [(1, "20 %"), (2, "70 %")]
    );
    assert_eq!(
        texts(&look(&scratch, Stat::CpuHeat)),
        [(1, "40 °C"), (2, "70 °C")]
    );
    let cores = look(&scratch, Stat::Cores);
    assert_eq!(
        (texts(&cores), cores[0].levels.len()),
        (vec![(0, "80 %")], 4)
    );
    assert_eq!(names(&look(&scratch, Stat::Cpu)), ["#0", "#1"]);
    let info = "processor : 0\nmodel name : Xeon A\nphysical id : 0\n\nprocessor : 1\nmodel name : Xeon A\nphysical id : 1\n";
    put(&scratch, "proc/cpuinfo", info.as_bytes());
    assert_eq!(
        names(&look(&scratch, Stat::CpuHeat)),
        ["Xeon A (#0)", "Xeon A (#1)"]
    );
}

#[test]
fn a_processor_made_of_several_chips_shows_its_hottest() {
    let scratch = Scratch::new("sockets-chips");
    processor(&scratch, &["0", "0", "1", "1"]);
    heats(&scratch, "k10temp", &[40, 50, 70, 60]);
    let found = look(&scratch, Stat::CpuHeat);
    assert_eq!(texts(&found), [(1, "50 °C"), (2, "70 °C")]);
    processor(&scratch, &["0"; 4]);
    assert_eq!(texts(&look(&scratch, Stat::CpuHeat)), [(0, "60 °C")]);
}

#[test]
fn one_processor_reads_as_before() {
    for packages in [
        ["0"; 4],
        ["-1"; 4],
        ["0", "1", "2", "3"],
        ["", "é", "0", "0"],
    ] {
        let scratch = Scratch::new("sockets-one");
        processor(&scratch, &packages);
        put(&scratch, "proc/stat", times(&[10, 60, 30, 80]).as_bytes());
        heats(&scratch, "coretemp", &[40]);
        assert_eq!(texts(&look(&scratch, Stat::Cpu)), [(0, "45 %")]);
        assert_eq!(texts(&look(&scratch, Stat::CpuHeat)), [(0, "40 °C")]);
    }
}

#[test]
fn any_processors_read_like_the_times_added_by_hand() {
    let mut random = Random::from_clock();
    for _ in 0..ROUNDS {
        let scratch = Scratch::new("sockets-random");
        let sockets = 2 + random.below(7);
        let mut packages: Vec<usize> = (0..sockets * 2).map(|core| core % sockets).collect();
        packages.extend((0..random.below(20)).map(|_| random.below(sockets)));
        let written: Vec<String> = packages.iter().map(|p| (p * 3).to_string()).collect();
        let written: Vec<&str> = written.iter().map(|package| &**package).collect();
        processor(&scratch, &written);
        let mut reader = Reader::new(scratch.path());
        let start = Instant::now();
        let mut totals = vec![[0; 2]; packages.len()];
        for look in 0..3u32 {
            let mut spent = vec![[0u64; 2]; sockets];
            let mut stat = "cpu  1 1 1 1\n".to_owned();
            for (core, total) in totals.iter_mut().enumerate() {
                let more = [random.below(500) as u64, 1 + random.below(500) as u64];
                for side in 0..2 {
                    total[side] += more[side];
                    spent[packages[core]][side] += more[side];
                }
                stat += &format!("cpu{core} {} 0 0 {} 0 0 0 0\n", total[0], total[1]);
            }
            put(&scratch, "proc/stat", stat.as_bytes());
            let found = reader.read(&[Stat::Cpu], &WORDS, start + LATER * look);
            assert_eq!(found.len(), sockets, "seed {}", random.seed);
            for (reading, [busy, idle]) in found.iter().zip(spent) {
                let share = busy as f32 / (busy + idle) as f32;
                let near = (reading.levels[0] - share).abs() < 0.0001;
                assert!(near, "seed {} {reading:?} {share}", random.seed);
            }
        }
    }
}
