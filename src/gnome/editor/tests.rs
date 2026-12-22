use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use adw::prelude::*;

use super::markup::{Look, Piece, styled};
use super::{Editor, is_image, is_markdown};
use crate::gnome::actions::tests::with_gtk;

fn escape(ch: char) -> String {
    match ch {
        '&' => "&amp;".to_owned(),
        '<' => "&lt;".to_owned(),
        '>' => "&gt;".to_owned(),
        '"' => "&quot;".to_owned(),
        ch => ch.to_string(),
    }
}

fn tags(look: &Look) -> (String, &'static str) {
    let size = |rank: u8| ["xx-large", "x-large", "large", "medium"][usize::from(rank) - 1];
    match look {
        Look::Bold => ("<b>".to_owned(), "</b>"),
        Look::Italic => ("<i>".to_owned(), "</i>"),
        Look::Strike => ("<s>".to_owned(), "</s>"),
        Look::Code => ("<tt>".to_owned(), "</tt>"),
        Look::Raised => ("<sup>".to_owned(), "</sup>"),
        Look::Lowered => ("<sub>".to_owned(), "</sub>"),
        Look::Heading(rank) => {
            let open = format!("<span weight=\"bold\" size=\"{}\">", size(*rank));
            (open, "</span>")
        }
        Look::Link(url) => {
            let url: String = url.chars().map(escape).collect();
            (format!("<a href=\"{url}\">"), "</a>")
        }
    }
}

fn marked(piece: &Piece) -> String {
    let mut spans: Vec<_> = piece.spans.iter().collect();
    spans.sort_by_key(|span| (span.start, std::cmp::Reverse(span.end)));
    let mut out = String::new();
    let end = piece.text.chars().count();
    let mut open: Vec<&super::markup::Span> = Vec::new();
    for (at, ch) in piece.text.chars().map(Some).chain([None]).enumerate() {
        while open.last().is_some_and(|span| span.end == at) {
            out.extend(open.pop().map(|span| tags(&span.look).1));
        }
        for span in spans.iter().filter(|span| span.start == at) {
            assert!(span.end <= end && span.start < span.end);
            out.push_str(&tags(&span.look).0);
            open.push(span);
        }
        out.extend(ch.map(escape));
    }
    assert!(open.is_empty());
    out
}

fn pango_markup(markdown: &str) -> String {
    styled(markdown, usize::MAX).iter().map(marked).collect()
}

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
fn editor_writes_typed_text_back_to_its_file() {
    let path = scratch("typed.md", b"# Old\n");
    with_gtk(move || {
        let editor = opened(&path);
        assert!(editor.text.is_editable());
        let buffer = editor.text.buffer();
        buffer.insert(&mut buffer.end_iter(), "new line\n");
        drop(editor);
        assert_eq!(fs::read_to_string(&path).unwrap(), "# Old\nnew line\n");
    });
}

fn opened(path: &Path) -> Editor {
    let editor = Editor::open(path, trame::locale::Language::English.strings());
    while !editor.loaded() {
        gtk::glib::MainContext::default().iteration(true);
    }
    editor
}

fn shown(editor: &Editor) -> String {
    let buffer = editor.text.buffer();
    let (start, end) = buffer.bounds();
    buffer.text(&start, &end, true).into()
}

#[test]
fn editor_follows_its_file_and_never_drops_a_version() {
    const BEFORE: &str = "one\nété\nthree\n";
    const AFTER: &str = "zero\none\nété\nthree\n";
    const THEIRS: &str = "theirs, longer than before";
    let path = scratch("followed.txt", BEFORE.as_bytes());
    let kept = path.with_file_name("followed.other-version-1.txt");
    with_gtk(move || {
        let editor = opened(&path);
        let buffer = editor.text.buffer();
        buffer.place_cursor(&buffer.iter_at_offset(9));
        let start = Instant::now();
        fs::write(&path, AFTER).unwrap();
        while shown(&editor) != AFTER {
            assert!(start.elapsed() < Duration::from_secs(20), "never followed");
            gtk::glib::MainContext::default().iteration(false);
        }
        assert_eq!(buffer.cursor_position(), 14);
        assert!(buffer.can_undo());
        buffer.insert(&mut buffer.start_iter(), "mine ");
        fs::write(&path, THEIRS).unwrap();
        editor.saver.borrow().as_ref().unwrap().follow();
        assert_eq!(shown(&editor), format!("mine {AFTER}"));
        drop(editor);
        assert_eq!(fs::read_to_string(&path).unwrap(), format!("mine {AFTER}"));
        assert_eq!(fs::read_to_string(&kept).unwrap(), THEIRS);
        fs::remove_file(&kept).unwrap();
    });
}

#[test]
fn pictures_open_as_images() {
    assert!(is_image(Path::new("/a/shot.PNG")));
    assert!(!is_image(Path::new("/a/notes.md")));
}

type Lit = Vec<(char, Vec<String>)>;

fn lit(pieces: &[Piece]) -> Lit {
    let mut all = Lit::new();
    for piece in pieces {
        let base = all.len();
        all.extend(piece.text.chars().map(|ch| (ch, Vec::new())));
        for span in &piece.spans {
            for (_, looks) in &mut all[base + span.start..base + span.end] {
                looks.push(format!("{:?}", span.look));
            }
        }
    }
    all.iter_mut().for_each(|(_, looks)| looks.sort());
    all
}

const BITS: [&str; 22] = [
    "# Title\n\n",
    "plain é text ",
    "**bold** ",
    "*soft ",
    "`code` ",
    "[a](https://b.c) ",
    "\n\n",
    "- item\n",
    "  - deeper\n",
    "3. three\n",
    "> said\n",
    "```\nlet a = 1;\n\n```\n",
    "| a | b |\n|---|---|\n| 1 | *2* |\n",
    "\n---\n",
    "~~gone~~ ",
    "- [x] done\n",
    "<b>html</b>\n",
    "* ",
    "\u{1F600}",
    "    indented\n",
    "![pic](x.png) ",
    "\\\n",
];

#[test]
fn editor_markup_is_the_same_whole_or_in_pieces() {
    for seed in 1..=800_u64 {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut random = |limit: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as usize % limit
        };
        let text: String = (0..random(60)).map(|_| BITS[random(BITS.len())]).collect();
        let whole = styled(&text, usize::MAX);
        assert!(whole.len() <= 1);
        let size = random(80) + 1;
        assert_eq!(
            lit(&styled(&text, size)),
            lit(&whole),
            "seed {seed}, size {size}: {text:?}"
        );
    }
}
