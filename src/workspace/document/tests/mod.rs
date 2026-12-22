mod editing;
mod folding;
mod following;

use std::fs;
use std::path::{Path, PathBuf};

use super::{Document, LineKind, Move, PreviewLine, Ruler, is_markdown, preview};
use crate::files::MAX_TEXT;

fn scratch(name: &str, bytes: &[u8]) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("trame-document-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn cell(c: char) -> f32 {
    match c {
        '\t' => 4.0,
        '\r' => 0.0,
        _ => 1.0,
    }
}

fn ruled<T>(room: usize, rows: usize, act: impl FnOnce(&mut Ruler) -> T) -> T {
    act(&mut Ruler {
        room: room as f32,
        rows,
        advance: &mut cell,
    })
}

fn go(document: &mut Document, step: Move) {
    ruled(1000, 4, |ruler| document.go(step, ruler));
}

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % limit
    }

    fn text(&mut self, longest: usize) -> String {
        const PARTS: [&str; 10] = ["a", "b", "é", " ", " ", "\t", "\n", "語", "🙂", "-"];
        let length = self.below(longest + 1);
        (0..length)
            .map(|_| PARTS[self.below(PARTS.len())])
            .collect()
    }
}

fn line(kind: LineKind, indent: usize, text: &str) -> PreviewLine {
    PreviewLine {
        kind,
        indent,
        text: text.to_owned(),
    }
}

#[test]
fn markdown_is_told_by_its_extension() {
    assert!(is_markdown(Path::new("/a/README.md")));
    assert!(is_markdown(Path::new("notes.MARKDOWN")));
    assert!(!is_markdown(Path::new("main.rs")));
}

#[test]
fn preview_splits_headings_lists_and_code() {
    let shown =
        preview("# Title\n\nSome *soft* `code`.\n\n- one\n- [x] two\n\n```\nfn a()\n\nb\n```\n");
    assert_eq!(
        shown,
        [
            line(LineKind::Heading(1), 0, "Title"),
            line(LineKind::Blank, 0, ""),
            line(LineKind::Text, 0, "Some soft code."),
            line(LineKind::Blank, 0, ""),
            line(LineKind::Text, 0, "• one"),
            line(LineKind::Text, 0, "• [x] two"),
            line(LineKind::Blank, 0, ""),
            line(LineKind::Code, 0, "fn a()"),
            line(LineKind::Code, 0, ""),
            line(LineKind::Code, 0, "b"),
        ]
    );
}

#[test]
fn typing_edits_lines_and_saves_once() {
    let path = scratch("typing.txt", b"ab\ncd");
    let mut document = Document::open(&path);
    go(&mut document, Move::Right);
    assert!(document.insert("X\nY"));
    assert_eq!(document.lines(), ["aX", "Yb", "cd"]);
    assert_eq!(document.cursor(), (1, 1));
    assert!(document.erase(Move::Left));
    assert!(document.erase(Move::Left));
    assert_eq!(document.lines(), ["aXb", "cd"]);
    go(&mut document, Move::End);
    assert!(document.erase(Move::Right));
    assert_eq!(document.lines(), ["aXbcd"]);
    assert!(document.save_at().is_some());
    document.save().unwrap();
    assert_eq!(document.save_at(), None);
    assert_eq!(fs::read_to_string(&path).unwrap(), "aXbcd");
    fs::remove_file(&path).unwrap();
}

#[test]
fn moving_keeps_the_column_on_char_boundaries() {
    let path = scratch("moves.txt", "éa\nb".as_bytes());
    let mut document = Document::open(&path);
    go(&mut document, Move::Right);
    assert_eq!(document.cursor(), (0, 2));
    go(&mut document, Move::Down);
    assert_eq!(document.cursor(), (1, 1));
    document.place((0, 1), false);
    assert_eq!(document.cursor(), (0, 0));
    drop(document);
    fs::remove_file(&path).unwrap();
}

#[test]
fn large_or_binary_files_stay_read_only() {
    let binary = scratch("binary.bin", &[0xff, 0xfe, b'a']);
    let mut document = Document::open(&binary);
    assert!(!document.is_editable());
    assert!(!document.insert("x"));
    drop(document);
    assert_eq!(fs::read(&binary).unwrap(), [0xff, 0xfe, b'a']);
    let big = scratch("big.txt", &vec![b'a'; MAX_TEXT as usize + 1]);
    assert!(!Document::open(&big).is_editable());
    fs::remove_file(&binary).unwrap();
    fs::remove_file(&big).unwrap();
}

#[test]
fn markdown_opens_in_preview_and_toggles_to_editing() {
    let path = scratch("notes.md", b"# Hi");
    let mut document = Document::open(&path);
    assert!(document.preview().is_some());
    assert!(!document.insert("x"));
    document.toggle_preview();
    assert!(document.preview().is_none());
    assert!(document.insert("x"));
    document.toggle_preview();
    assert_eq!(
        document.preview().unwrap(),
        [line(LineKind::Text, 0, "x# Hi")]
    );
    drop(document);
    fs::remove_file(&path).unwrap();
}

#[test]
fn pictures_open_as_pictures_and_stay_read_only() {
    let png = crate::files::encode_png(3, 2, &[0; 24]).unwrap();
    let path = scratch("tiny.PNG", &png);
    let mut document = Document::open(&path);
    let picture = document.picture().expect("a picture");
    assert_eq!((picture.width, picture.height), (3, 2));
    assert!(!document.insert("x"));
    drop(document);
    assert_eq!(fs::read(&path).unwrap(), png);
    let broken = scratch("broken.png", b"not a picture");
    assert!(Document::open(&broken).picture().is_none());
    let notes = scratch("notes.txt", b"a");
    assert!(Document::open(&notes).picture().is_none());
    fs::remove_file(&notes).unwrap();
    fs::remove_file(&path).unwrap();
    fs::remove_file(&broken).unwrap();
}

#[test]
fn svg_pictures_open_rasterised_and_capped() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="8000" height="4000"><rect width="8000" height="4000" fill="red"/></svg>"#;
    let path = scratch("wide.svg", svg);
    let document = Document::open(&path);
    let picture = document.picture().expect("a picture");
    assert_eq!((picture.width, picture.height), (2048, 1024));
    drop(document);
    let broken = scratch("broken.svg", b"<svg");
    assert!(Document::open(&broken).picture().is_none());
    fs::remove_file(&path).unwrap();
    fs::remove_file(&broken).unwrap();
}
