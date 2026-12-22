use std::fs;

use super::super::{Document, Move, Spot};
use super::{Random, ruled, scratch};

const SEEDS: u64 = 600;

fn opened(name: &str, text: &str) -> Document {
    Document::open(&scratch(name, text.as_bytes()))
}

fn close(document: Document) {
    let path = document.path().to_path_buf();
    drop(document);
    fs::remove_file(path).unwrap();
}

fn offset(document: &Document, (line, column): Spot) -> usize {
    let before = &document.lines()[..line];
    before.iter().map(|line| line.len() + 1).sum::<usize>() + column
}

fn random_spot(document: &Document, random: &mut Random) -> Spot {
    let line = random.below(document.lines().len());
    let text = &document.lines()[line];
    let mut stops: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    stops.push(text.len());
    (line, stops[random.below(stops.len())])
}

#[test]
fn a_selection_is_the_exact_text_between_two_spots() {
    for seed in 1..=SEEDS {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let text = random.text(60);
        let mut document = opened("select.txt", &text);
        let (from, to) = (
            random_spot(&document, &mut random),
            random_spot(&document, &mut random),
        );
        document.place(from, false);
        document.place(to, true);
        let mut ends = [offset(&document, from), offset(&document, to)];
        ends.sort();
        let wanted = &text[ends[0]..ends[1]];
        assert_eq!(
            document.selected_text().unwrap_or_default(),
            wanted,
            "seed {seed}"
        );
        assert_eq!(document.cut(), !wanted.is_empty());
        assert_eq!(document.insert(wanted), !wanted.is_empty());
        assert_eq!(document.text(), text, "seed {seed}");
        close(document);
    }
}

#[test]
fn undo_goes_back_to_the_start_and_redo_to_the_end() {
    for seed in 1..=SEEDS {
        let mut random = Random(seed.wrapping_mul(0xD1B5_4A32_D192_ED03));
        let text = random.text(40);
        let mut document = opened("undo.txt", &text);
        for _ in 0..random.below(30) {
            let spot = random_spot(&document, &mut random);
            let extend = random.below(3) == 0;
            document.place(spot, extend);
            match random.below(6) {
                0 => _ = document.erase(Move::Left),
                1 => _ = document.erase(Move::WordRight),
                2 => _ = document.erase(Move::WordLeft),
                _ => _ = document.insert(&random.text(6)),
            }
        }
        let edited = document.text();
        while document.undo() {}
        assert_eq!(document.text(), text, "seed {seed}");
        while document.redo() {}
        assert_eq!(document.text(), edited, "seed {seed}");
        close(document);
    }
}

#[test]
fn typing_replaces_the_selection_and_undoes_by_word() {
    let mut document = opened("words.txt", "old text");
    document.select_all();
    for typed in ["n", "e", "w", " ", "o", "n", "e"] {
        assert!(document.insert(typed));
    }
    assert_eq!(document.text(), "new one");
    assert!(document.undo());
    assert_eq!(document.text(), "new");
    assert!(document.undo());
    assert_eq!(document.text(), "old text");
    assert!(!document.undo());
    close(document);
}

#[test]
fn words_and_lines_are_picked_whole() {
    let mut document = opened("picked.txt", "let été_1 = a;\n\nend");
    document.select_word((0, 5));
    assert_eq!(document.selected_text().as_deref(), Some("été_1"));
    document.select_line(0);
    assert_eq!(
        document.selected_text().as_deref(),
        Some("let été_1 = a;\n")
    );
    document.select_line(9);
    assert_eq!(document.selected_text().as_deref(), Some("end"));
    document.select_word((1, 0));
    assert_eq!(document.selected_text(), None);
    document.place((0, 0), false);
    let stops: Vec<Spot> = std::iter::from_fn(|| {
        let before = document.cursor();
        ruled(80, 4, |ruler| document.go(Move::WordRight, ruler));
        (document.cursor() != before).then(|| document.cursor())
    })
    .collect();
    assert_eq!(
        stops,
        [
            (0, 4),
            (0, 12),
            (0, 14),
            (0, 15),
            (0, 16),
            (1, 0),
            (2, 0),
            (2, 3)
        ]
    );
    ruled(80, 4, |ruler| document.go(Move::Top, ruler));
    assert_eq!(document.cursor(), (0, 0));
    close(document);
}

#[test]
fn windows_line_ends_stay_whole() {
    let mut document = opened("ends.txt", "ab\r\ncd\r\n");
    ruled(80, 4, |ruler| document.go(Move::End, ruler));
    assert!(document.insert("x\ny"));
    assert_eq!(document.text(), "abx\r\ny\r\ncd\r\n");
    close(document);
}

#[test]
fn a_read_only_file_is_never_changed() {
    let mut document = opened("locked.bin", "");
    fs::write(document.path(), [0xff, b'a', b'\n', b'b']).unwrap();
    assert!(document.follow());
    document.select_all();
    assert!(document.selected_text().is_some());
    for changed in [
        document.insert("x"),
        document.erase(Move::Left),
        document.undo(),
        document.redo(),
    ] {
        assert!(!changed);
    }
    assert_eq!(document.save_at(), None);
    close(document);
}
