use std::time::{Duration, Instant};

use trame::host::system::{Reader, Reading, Stat};

use super::WORDS;
use super::tree::{FILES, planted, put};
use crate::random::Random;

const ROUNDS: usize = 300;
const ODD: [&str; 11] = [
    "",
    "-1",
    "NaN",
    "inf",
    "18446744073709551615",
    "cpu",
    ":",
    "/",
    "é",
    " ",
    "\n",
];

fn spoiled(text: &str, random: &mut Random) -> Vec<u8> {
    let mut words: Vec<&str> = text.split_inclusive([' ', '\n']).collect();
    for _ in 0..random.below(4) {
        let at = random.below(words.len());
        words[at] = ODD[random.below(ODD.len())];
    }
    let mut bytes = words.concat().into_bytes();
    if random.below(10) == 0 {
        bytes.insert(random.below(bytes.len() + 1), 0xff);
    }
    bytes
}

fn assert_sane(reading: &Reading, seed: u64) {
    let within = |level: &f32| (0.0..=1.0).contains(level);
    assert!(reading.levels.iter().all(within), "seed {seed} {reading:?}");
    assert!(!reading.text.is_empty(), "seed {seed} {reading:?}");
    for bad in ["NaN", "inf"] {
        assert!(!reading.text.contains(bad), "seed {seed} {reading:?}");
    }
}

#[test]
fn broken_files_never_break_the_reader() {
    let mut random = Random::from_clock();
    let scratch = planted("system-broken");
    let mut reader = Reader::new(scratch.path());
    let start = Instant::now();
    for round in 0..ROUNDS {
        for (file, text) in FILES {
            put(&scratch, file, &spoiled(text, &mut random));
        }
        if round % 10 == 0 {
            reader = Reader::new(scratch.path());
        }
        let now = start + Duration::from_millis(random.below(9_000) as u64);
        let readings = reader.read(&Stat::ALL, &WORDS, now);
        for reading in &readings {
            assert_sane(reading, random.seed);
        }
        for pair in readings.windows(2).filter(|p| p[0].stat == p[1].stat) {
            let numbers = [0, 1].map(|side| pair[side].piece.as_ref().map(|piece| piece.number));
            assert!(numbers[0] < numbers[1], "seed {} {pair:?}", random.seed);
        }
    }
}
