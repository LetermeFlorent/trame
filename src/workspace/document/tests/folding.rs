use std::fs;
use std::time::{Duration, Instant};

use super::super::fold::fold;
use super::super::{Document, Move, Shown};
use super::{Random, cell, ruled, scratch};

const SEEDS: u64 = 600;

fn slices(document: &Document) -> Vec<&str> {
    let text = |row: &Shown| &document.lines()[row.line][row.start..row.end];
    document.shown().iter().map(text).collect()
}

#[test]
fn every_character_lands_on_one_row_that_fits() {
    for seed in 1..=SEEDS {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let line = random.text(200).replace('\n', "");
        let room = 1 + random.below(30);
        let starts = ruled(room, 1, |ruler| fold(&line, ruler));
        assert_eq!(starts[0], 0, "seed {seed}");
        let ends = starts[1..].iter().copied().chain([line.len()]);
        for (start, end) in starts.iter().copied().zip(ends) {
            assert!(start < end || line.is_empty(), "seed {seed}");
            let row = &line[start..end];
            let width: f32 = row.chars().map(cell).sum();
            let alone = row.chars().count() == 1;
            assert!(width <= room as f32 || alone, "seed {seed}: {row:?}");
        }
    }
}

#[test]
fn words_stay_whole_when_they_fit() {
    let line = "one two three";
    assert_eq!(ruled(8, 1, |ruler| fold(line, ruler)), [0, 8]);
    assert_eq!(ruled(4, 1, |ruler| fold(line, ruler)), [0, 4, 8, 12]);
    assert_eq!(ruled(4, 1, |ruler| fold("", ruler)), [0]);
}

#[test]
fn scrolling_shows_every_row_once() {
    for seed in 1..=SEEDS {
        let mut random = Random(seed.wrapping_mul(0xD1B5_4A32_D192_ED03));
        let path = scratch("rows.txt", random.text(150).as_bytes());
        let mut document = Document::open(&path);
        let (room, rows) = (1 + random.below(12), 1 + random.below(6));
        let mut seen: Vec<Shown> = Vec::new();
        ruled(room, rows, |ruler| {
            loop {
                document.arrange(ruler);
                let fresh: Vec<Shown> = document
                    .shown()
                    .iter()
                    .take(rows)
                    .filter(|row| !seen.contains(row))
                    .copied()
                    .collect();
                if fresh.is_empty() {
                    break;
                }
                seen.extend(fresh);
                document.scroll_by(1, ruler);
            }
            document.scroll_by(-10_000, ruler);
            document.arrange(ruler);
        });
        assert_eq!(document.shown().first(), seen.first(), "seed {seed}");
        let mut text = String::new();
        for row in &seen {
            text.push_str(&document.lines()[row.line][row.start..row.end]);
            text.push_str(if row.last { "\n" } else { "" });
        }
        assert_eq!(text, document.text() + "\n", "seed {seed}");
        drop(document);
        fs::remove_file(&path).unwrap();
    }
}

#[test]
fn the_caret_is_always_on_one_shown_row() {
    const STEPS: [Move; 12] = [
        Move::Left,
        Move::Right,
        Move::Up,
        Move::Down,
        Move::Home,
        Move::End,
        Move::PageUp,
        Move::PageDown,
        Move::WordLeft,
        Move::WordRight,
        Move::Top,
        Move::Bottom,
    ];
    for seed in 1..=SEEDS {
        let mut random = Random(seed.wrapping_mul(0x2545_F491_4F6C_DD1D));
        let path = scratch("caret.txt", random.text(150).as_bytes());
        let mut document = Document::open(&path);
        let (room, rows) = (1 + random.below(12), 1 + random.below(6));
        for _ in 0..60 {
            ruled(room, rows, |ruler| {
                let step = STEPS[random.below(STEPS.len())];
                match random.below(4) {
                    0 => document.extend(step, ruler),
                    1 => _ = document.insert(&random.text(5)),
                    _ => document.go(step, ruler),
                }
                document.reveal(ruler);
                document.arrange(ruler);
            });
            let caret = document.cursor();
            let rows_with = document.shown().iter().take(rows);
            let count = rows_with.filter(|row| row.holds(caret)).count();
            assert_eq!(count, 1, "seed {seed}, {caret:?}");
        }
        drop(document);
        fs::remove_file(&path).unwrap();
    }
}

#[test]
fn moving_down_keeps_the_place_through_short_rows() {
    let path = scratch("place.txt", b"abcdef\nx\nabcdef gh");
    let mut document = Document::open(&path);
    document.place((0, 4), false);
    let mut stops = Vec::new();
    for _ in 0..4 {
        ruled(7, 5, |ruler| document.go(Move::Down, ruler));
        stops.push(document.cursor());
    }
    assert_eq!(stops, [(1, 1), (2, 4), (2, 9), (2, 9)]);
    ruled(7, 5, |ruler| document.arrange(ruler));
    assert_eq!(slices(&document), ["abcdef", "x", "abcdef ", "gh"]);
    drop(document);
    fs::remove_file(&path).unwrap();
}

#[test]
fn a_huge_line_stays_quick() {
    let path = scratch("huge.txt", &b"word ".repeat(700_000));
    let mut document = Document::open(&path);
    let start = Instant::now();
    ruled(100, 40, |ruler| {
        document.arrange(ruler);
        for _ in 0..200 {
            document.scroll_by(3, ruler);
            document.go(Move::PageDown, ruler);
            document.reveal(ruler);
            document.arrange(ruler);
        }
        document.go(Move::Bottom, ruler);
        document.reveal(ruler);
        document.arrange(ruler);
    });
    assert!(document.shown().last().unwrap().last);
    let taken = start.elapsed();
    assert!(taken < Duration::from_secs(5), "{taken:?}");
    drop(document);
    fs::remove_file(&path).unwrap();
}
