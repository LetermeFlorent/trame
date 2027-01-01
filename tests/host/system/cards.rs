use std::fs;
use std::io::Read;
use std::os::fd::FromRawFd;
use std::os::unix::ffi::OsStrExt;
use std::time::{Duration, Instant};

use trame::host::system::{Reader, Stat, Strain};

use super::WORDS;
use super::machine::{Card, GIB, device, look, names, plug, texts, unplug};
use super::tree::put;
use crate::random::Random;
use crate::scratch::Scratch;

const ROUNDS: usize = 300;
const AFTER: Duration = Duration::from_secs(31);
const BIG: Card = Card {
    slot: "03:00.0",
    busy: "80\n",
    memory: 16 * GIB,
};
const SMALL: Card = Card {
    slot: "13:00.0",
    busy: "3\n",
    memory: GIB,
};

#[test]
fn each_card_has_its_own_figures_the_biggest_first() {
    let scratch = Scratch::new("cards-two");
    plug(&scratch, 0, &SMALL);
    plug(&scratch, 1, &BIG);
    let busy = look(&scratch, Stat::Gpu);
    assert_eq!(texts(&busy), [(1, "80 %"), (2, "3 %")]);
    assert_eq!(
        [busy[0].strain, busy[1].strain],
        [Strain::High, Strain::Calm]
    );
    let memory = look(&scratch, Stat::GpuMemory);
    assert_eq!(texts(&memory), [(1, "4,0 / 16 Go"), (2, "0,2 / 1,0 Go")]);
    assert_eq!(
        texts(&look(&scratch, Stat::GpuHeat)),
        [(1, "50 °C"), (2, "50 °C")]
    );
}

#[test]
fn one_card_reads_as_before_and_none_reads_nothing() {
    let scratch = Scratch::new("cards-one");
    assert!(look(&scratch, Stat::Gpu).is_empty());
    plug(&scratch, 0, &BIG);
    for stat in [Stat::Gpu, Stat::GpuMemory, Stat::GpuHeat] {
        let found = look(&scratch, stat);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].piece, None, "{stat:?}");
    }
}

#[test]
fn the_order_stays_when_the_system_numbers_the_cards_differently() {
    let slots: Vec<String> = (0..8).map(|index| format!("0{index}:00.0")).collect();
    let found = [false, true].map(|turned| {
        let scratch = Scratch::new("cards-turned");
        for (index, slot) in slots.iter().enumerate() {
            let busy = index.to_string();
            let card = Card {
                slot,
                busy: &busy,
                memory: GIB,
            };
            plug(&scratch, if turned { 7 - index } else { index }, &card);
        }
        let mut reader = Reader::new(scratch.path());
        let start = Instant::now();
        let first = reader.read(&[Stat::Gpu], &WORDS, start);
        assert_eq!(reader.read(&[Stat::Gpu], &WORDS, start + AFTER), first);
        first
    });
    assert_eq!(found[0], found[1]);
    assert_eq!(found[0].len(), 8);
    assert_eq!(texts(&found[0])[7], (8, "7 %"));
}

#[test]
fn a_sleeping_card_is_shown_at_rest_and_never_opened() {
    let scratch = Scratch::new("cards-asleep");
    plug(&scratch, 0, &SMALL);
    plug(&scratch, 1, &BIG);
    let folder = device(BIG.slot);
    put(
        &scratch,
        &format!("{folder}/power/runtime_status"),
        b"suspended\n",
    );
    let wake = ["gpu_busy_percent", "mem_info_vram_used"].map(|file| format!("{folder}/{file}"));
    let heat = format!("{folder}/hwmon/hwmon3/temp1_input");
    let watch = unsafe { libc::inotify_init1(libc::IN_NONBLOCK) };
    let mut opened = unsafe { fs::File::from_raw_fd(watch) };
    for file in wake.iter().chain([&heat]) {
        let path = scratch.path().join(file);
        let path = std::ffi::CString::new(path.as_os_str().as_bytes()).expect("a path");
        assert!(unsafe { libc::inotify_add_watch(watch, path.as_ptr(), libc::IN_OPEN) } >= 0);
    }
    let mut reader = Reader::new(scratch.path());
    let all = [Stat::Gpu, Stat::GpuMemory, Stat::GpuHeat];
    for look in 0..3 {
        let found = reader.read(&all, &WORDS, Instant::now() + AFTER * look);
        let asleep = found.iter().filter(|reading| reading.text == "en veille");
        let asleep: Vec<_> = asleep.collect();
        assert_eq!(asleep.len(), 3, "{found:?}");
        for reading in asleep {
            assert_eq!(reading.levels, [0.0]);
            assert_eq!(reading.piece.as_ref().map(|piece| piece.number), Some(1));
        }
    }
    assert!(opened.read(&mut [0; 256]).is_err(), "the card was opened");
    fs::read(scratch.path().join(heat)).expect("reads");
    assert!(opened.read(&mut [0; 256]).is_ok());
}

#[test]
fn cards_coming_and_going_are_followed() {
    let scratch = Scratch::new("cards-moving");
    plug(&scratch, 0, &SMALL);
    let mut reader = Reader::new(scratch.path());
    let start = Instant::now();
    let mut read = |now| reader.read(&[Stat::Gpu, Stat::GpuHeat], &WORDS, now);
    assert_eq!(texts(&read(start)), [(0, "3 %"), (0, "50 °C")]);
    plug(&scratch, 1, &BIG);
    let both = [(1, "80 %"), (2, "3 %"), (1, "50 °C"), (2, "50 °C")];
    assert_eq!(texts(&read(start + AFTER)), both);
    unplug(&scratch, 1, BIG.slot);
    assert_eq!(texts(&read(start + AFTER)), [(2, "3 %"), (2, "50 °C")]);
    assert_eq!(texts(&read(start + AFTER * 2)), [(0, "3 %"), (0, "50 °C")]);
    unplug(&scratch, 0, SMALL.slot);
    assert!(read(start + AFTER * 3).is_empty());
}

#[test]
fn cards_are_named_and_twins_told_apart() {
    let scratch = Scratch::new("cards-names");
    plug(&scratch, 0, &SMALL);
    plug(&scratch, 1, &BIG);
    let bare = ["0000:03:00.0", "0000:13:00.0"];
    assert_eq!(names(&look(&scratch, Stat::Gpu)), bare);

    let wide = "1002  AMD\n\t13c0  Wrong\n\t7590  Navi 44 [Radeon Wide]\n\t\t1002 7590  Inner\n1003  Other\n\t7590  Bad\n";
    put(&scratch, "usr/share/hwdata/pci.ids", wide.as_bytes());
    let twins = ["Radeon Wide (0000:03:00.0)", "Radeon Wide (0000:13:00.0)"];
    assert_eq!(names(&look(&scratch, Stat::Gpu)), twins);

    let exact = "# list\n1.0.0\n7590,\tC0,\tRadeon One\n7590,\tC5,\tRadeon Two\n";
    put(&scratch, "usr/share/libdrm/amdgpu.ids", exact.as_bytes());
    let revision = format!("{}/revision", device(SMALL.slot));
    put(&scratch, &revision, b"0xc5\n");
    assert_eq!(
        names(&look(&scratch, Stat::Gpu)),
        ["Radeon One", "Radeon Two"]
    );
    put(&scratch, &revision, b"0xff\n");
    assert_eq!(
        names(&look(&scratch, Stat::Gpu)),
        ["Radeon One", "Radeon Wide"]
    );
}

#[test]
fn any_set_of_cards_reads_like_the_files_read_by_hand() {
    let mut random = Random::from_clock();
    let odd = ["", "-1", "NaN", "inf", "é", "1e999", "card"];
    for _ in 0..ROUNDS {
        let scratch = Scratch::new("cards-random");
        let count = random.below(9);
        let mut expected = Vec::new();
        for index in 0..count {
            let slot = format!("{:02x}:00.0", random.below(25) * 10 + index);
            let memory = random.below(3) as u64 * GIB;
            let value = random.below(140);
            let broken = random.below(4) == 0;
            let busy = match broken {
                true => odd[random.below(odd.len())].to_owned(),
                false => format!("{value}\n"),
            };
            let card = Card {
                slot: &slot,
                busy: &busy,
                memory,
            };
            plug(&scratch, index, &card);
            let text = format!("{} %", value.min(100));
            expected.push((u64::MAX - memory, slot, (!broken).then_some(text)));
        }
        expected.sort();
        let several = count > 1;
        let numbered = expected.iter().enumerate();
        let expected: Vec<(usize, &str)> = numbered
            .filter_map(|(index, (_, _, text))| {
                let number = if several { index + 1 } else { 0 };
                Some((number, text.as_deref()?))
            })
            .collect();
        let found = look(&scratch, Stat::Gpu);
        assert_eq!(texts(&found), expected, "seed {}", random.seed);
    }
}
