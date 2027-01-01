use std::time::{Duration, Instant};

use trame::host::system::{Reader, Reading, Stat};

use super::WORDS;
use super::machine::{device, disk, folder, link, look, names, texts};
use super::tree::put;
use crate::random::Random;
use crate::scratch::Scratch;

const JUNK: [&str; 21] = [
    "36",
    "0:38",
    "/",
    "-",
    " - ",
    "/dev/sda1",
    "/dev/sdb1",
    "/dev/../..",
    "\\040",
    "\\9",
    "\\",
    "é",
    "",
    "\n",
    "/mnt",
    "ext4",
    "sda",
    "sdb",
    "99999999999999999999",
    "7",
    "12",
];
const ROUNDS: usize = 300;
const LATER: Duration = Duration::from_secs(2);
const HOME: (&str, &str, &str) = ("252:0", "/", "/dev/mapper/home");
const BOX: (&str, &str, &str) = ("0:38", "/box", "/dev/sdb1");
const DATA: (&str, &str, &str) = ("0:39", "/mnt/my\\040data", "/dev/sda1");

fn mounts(scratch: &Scratch, list: &[(&str, &str, &str)]) {
    let line = |(number, point, source): &(&str, &str, &str)| {
        format!("36 35 {number} / {point} rw,noatime shared:1 - ext4 {source} rw\n")
    };
    let text: String = list.iter().map(line).collect();
    put(scratch, "proc/self/mountinfo", text.as_bytes());
}

fn size(reading: &Reading) -> Option<&str> {
    Some(reading.text.split_once(" / ")?.1)
}

fn two_disks(name: &str) -> Scratch {
    let scratch = Scratch::new(name);
    disk(&scratch, "sda", "01:00.0", "Plain\n", &["sda1", "sda2"]);
    disk(&scratch, "sdb", "02:00.0", "Home\n", &["sdb1"]);
    scratch
}

#[test]
fn each_real_disk_is_shown_once_the_one_of_the_home_first() {
    let scratch = two_disks("disks-two");
    folder(&scratch, "mnt/my data");
    folder(&scratch, "snap");
    folder(&scratch, "sys/block/dm-0/slaves/loop1");
    folder(&scratch, "sys/class/block/dm-0/slaves/loop1");
    link(&scratch, "sys/dev/block/252:0", "sys/block/dm-0");
    for (block, file) in [
        ("loop1", "/box/home.img\n"),
        ("loop2", "/mnt/my data/snap\n"),
    ] {
        let backing = format!("sys/class/block/{block}/loop/backing_file");
        put(&scratch, &backing, file.as_bytes());
    }
    let others = [
        ("0:9", "/proc", "proc"),
        ("0:39", "/mnt/my\\040data/again", "/dev/sda1"),
        ("7:2", "/snap", "/dev/loop2"),
        ("0:77", "/net", "server:/share"),
    ];
    mounts(&scratch, &[&[HOME, BOX, DATA][..], &others].concat());
    let all = look(&scratch, Stat::Disk);
    assert_eq!(names(&all), ["Home", "Plain"]);
    mounts(&scratch, &[HOME, BOX, DATA]);
    assert_eq!(size(&all[1]), size(&look(&scratch, Stat::Disk)[1]));
}

#[test]
fn only_real_disks_with_something_in_have_a_traffic() {
    let scratch = two_disks("disks-traffic");
    disk(&scratch, "sr0", "04:00.0", "Reader\n", &[]);
    disk(&scratch, "sdz", "05:00.0", "No card in\n", &[]);
    let size = format!("{}/block/sdz/size", device("05:00.0"));
    put(&scratch, &size, b"0\n");
    mounts(&scratch, &[("0:38", "/", "/dev/sdb1")]);
    let blocks = ["sda", "sda1", "sdb", "sr0", "sdz", "loop1"];
    let count = |read: u64| {
        let line = |block: &&str| format!("8 1 {block} 1 0 {read} 0 1 0 9 0\n");
        let text: String = blocks.iter().map(line).collect();
        put(&scratch, "proc/diskstats", text.as_bytes());
    };
    let mut reader = Reader::new(scratch.path());
    let start = Instant::now();
    count(10);
    let first = reader.read(&[Stat::DiskTraffic], &WORDS, start);
    assert_eq!(names(&first), ["Home", "Plain"]);
    count(18);
    let second = reader.read(&[Stat::DiskTraffic], &WORDS, start + LATER);
    let moved = "↓ 2,0 Ko  ↑ 0 o";
    assert_eq!(texts(&second), [(1, moved), (2, moved)]);
}

#[test]
fn partitions_of_one_disk_are_added_up() {
    let scratch = two_disks("disks-parts");
    folder(&scratch, "mnt/a");
    folder(&scratch, "mnt/b");
    let home = ("0:38", "/", "/dev/sdb1");
    let first = ("0:39", "/mnt/a", "/dev/sda1");
    let second = ("0:40", "/mnt/b", "/dev/sda2");
    mounts(&scratch, &[home, first]);
    let one = look(&scratch, Stat::Disk);
    mounts(&scratch, &[home, first, second]);
    let both = look(&scratch, Stat::Disk);
    assert_eq!((one.len(), both.len()), (2, 2));
    assert!((one[1].levels[0] - both[1].levels[0]).abs() < 0.01);
    assert_ne!(one[1].text, both[1].text);
}

#[test]
fn a_single_disk_in_use_reads_as_before() {
    let empty = Scratch::new("disks-none");
    let before = look(&empty, Stat::Disk);
    let scratch = two_disks("disks-one");
    let alone = [
        vec![("0:38", "/", "/dev/sdb1")],
        vec![("0:38", "/", "server:/home"), ("0:39", "/mnt", "/dev/sda1")],
        vec![("0:38", "/", "/dev/mapper/gone")],
        vec![],
    ];
    for list in alone {
        mounts(&scratch, &list);
        let found = look(&scratch, Stat::Disk);
        assert_eq!(found.len(), before.len(), "{list:?}");
        assert!(found.iter().all(|reading| reading.piece.is_none()));
    }
}

#[test]
fn a_loop_inside_itself_ends() {
    let scratch = two_disks("disks-loop");
    let file = "sys/class/block/loop1/loop/backing_file";
    put(&scratch, file, b"/image\n");
    mounts(&scratch, &[("7:1", "/", "/dev/loop1")]);
    assert!(look(&scratch, Stat::Disk).iter().all(|r| r.piece.is_none()));
}

#[test]
fn broken_lists_of_disks_never_break_the_reader() {
    let mut random = Random::from_clock();
    let scratch = two_disks("disks-random");
    for _ in 0..ROUNDS {
        for file in ["proc/self/mountinfo", "proc/diskstats"] {
            let count = random.below(80);
            let mut text = String::new();
            for _ in 0..count {
                text += JUNK[random.below(JUNK.len())];
                text += if random.below(8) == 0 { "\n" } else { " " };
            }
            put(&scratch, file, text.as_bytes());
        }
        let all = [Stat::Disk, Stat::DiskTraffic];
        let mut reader = Reader::new(scratch.path());
        for reading in reader.read(&all, &WORDS, Instant::now()) {
            let level = reading
                .levels
                .iter()
                .all(|level| (0.0..=1.0).contains(level));
            assert!(level && !reading.text.is_empty(), "seed {}", random.seed);
        }
    }
}
