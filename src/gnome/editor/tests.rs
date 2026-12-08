use std::fs;
use std::path::{Path, PathBuf};

use adw::prelude::*;

use super::file::{Loaded, MAX_BYTES, load};
use super::markup::preview_part;
use super::{Editor, is_image, is_markdown, pango_markup};
use crate::gnome::actions::tests::with_gtk;

fn scratch(name: &str, bytes: &[u8]) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("trame-editor-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn markdown_is_told_by_its_extension() {
    assert!(is_markdown(Path::new("/a/README.md")));
    assert!(is_markdown(Path::new("notes.MARKDOWN")));
    assert!(!is_markdown(Path::new("main.rs")));
    assert!(!is_markdown(Path::new("md")));
}

#[test]
fn editor_markup_styles_headings_and_inline_text() {
    assert_eq!(
        pango_markup("# Title\n\nSome *soft* and **bold** `code`."),
        "<span weight=\"bold\" size=\"xx-large\">Title</span>\n\nSome <i>soft</i> and <b>bold</b> <tt>code</tt>."
    );
    assert_eq!(
        pango_markup("### Small"),
        "<span weight=\"bold\" size=\"large\">Small</span>"
    );
}

#[test]
fn editor_markup_escapes_text_and_links() {
    assert_eq!(
        pango_markup("a < b & \"c\""),
        "a &lt; b &amp; &quot;c&quot;"
    );
    assert_eq!(
        pango_markup("[site](https://a.org/?x=1&y=2)"),
        "<a href=\"https://a.org/?x=1&amp;y=2\">site</a>"
    );
}

#[test]
fn editor_markup_lists_bullets_numbers_and_nesting() {
    assert_eq!(pango_markup("- one\n- two"), "• one\n• two");
    assert_eq!(pango_markup("3. c\n4. d"), "3. c\n4. d");
    assert_eq!(pango_markup("- a\n  - b\n- c"), "• a\n    • b\n• c");
    assert_eq!(pango_markup("- [x] done\n- [ ] todo"), "• ☑ done\n• ☐ todo");
}

#[test]
fn editor_markup_keeps_code_blocks_whole() {
    assert_eq!(
        pango_markup("Intro\n\n```\nfn a() {\n    1 < 2\n}\n```"),
        "Intro\n\n<tt>fn a() {\n    1 &lt; 2\n}</tt>"
    );
}

#[test]
fn editor_markup_leaves_one_blank_line_before_a_quote() {
    assert_eq!(
        pango_markup("1. a\n\n> said\n\nafter"),
        "1. a\n\n<i>said</i>\n\nafter"
    );
}

#[test]
fn editor_markup_lays_tables_out_in_rows() {
    assert_eq!(
        pango_markup("| a | b |\n|---|---|\n| 1 | 2 |"),
        "<b>a  │  b</b>\n1  │  2"
    );
}

#[test]
fn editor_loads_text_files_as_editable() {
    let path = scratch("plain.txt", "héllo\n".as_bytes());
    let loaded = load(&path).unwrap();
    assert_eq!(
        loaded,
        Loaded {
            text: "héllo\n".to_owned(),
            editable: true
        }
    );
}

#[test]
fn editor_never_edits_binary_or_cut_files() {
    let binary = scratch("blob.bin", &[0x66, 0xff, 0xfe, 0x67]);
    assert!(!load(&binary).unwrap().editable);
    let big = scratch("big.txt", &vec![b'a'; MAX_BYTES as usize + 1]);
    let loaded = load(&big).unwrap();
    assert!(!loaded.editable);
    assert_eq!(loaded.text.len() as u64, MAX_BYTES);
    assert!(load(&binary.with_file_name("missing.txt")).is_err());
}

#[test]
fn editor_writes_typed_text_back_to_its_file() {
    let path = scratch("typed.md", b"# Old\n");
    with_gtk(move || {
        let editor = Editor::open(&path, trame::locale::Language::English.strings());
        while !editor.loaded() {
            gtk::glib::MainContext::default().iteration(true);
        }
        assert!(editor.text.is_editable());
        let buffer = editor.text.buffer();
        buffer.insert(&mut buffer.end_iter(), "new line\n");
        drop(editor);
        assert_eq!(fs::read_to_string(&path).unwrap(), "# Old\nnew line\n");
    });
}

#[test]
fn preview_of_a_huge_document_stops_at_a_line_end() {
    let text = "ab\ncé\nlast";
    assert_eq!(preview_part(text, 100), text);
    assert_eq!(preview_part(text, 6), "ab");
    assert_eq!(preview_part(text, 7), "ab\ncé");
    assert_eq!(preview_part("ééé", 3), "é");
}

#[test]
fn pictures_open_as_images() {
    assert!(is_image(Path::new("/a/shot.PNG")));
    assert!(!is_image(Path::new("/a/notes.md")));
}
