mod tags;

use pulldown_cmark::{Event, Options, Parser};

const OPTIONS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_TASKLISTS);
const BULLET: &str = "• ";
const INDENT: &str = "    ";
const RULE: &str = "──────────";
const CELL_GAP: &str = "  │  ";
const DONE: &str = "☑ ";
const TODO: &str = "☐ ";

pub fn is_markdown(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"))
}

pub fn is_image(path: &std::path::Path) -> bool {
    const KINDS: [&str; 9] = [
        "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "ico", "tiff",
    ];
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| KINDS.iter().any(|kind| ext.eq_ignore_ascii_case(kind)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    Bold,
    Italic,
    Strike,
    Code,
    Raised,
    Lowered,
    Heading(u8),
    Link(String),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub look: Look,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Piece {
    pub text: String,
    pub spans: Vec<Span>,
}

pub fn styled(markdown: &str, size: usize) -> Vec<Piece> {
    let mut markup = Markup::default();
    for event in Parser::new_ext(markdown, OPTIONS) {
        if markup.text.len() >= size && !matches!(event, Event::End(_)) {
            markup.cut();
        }
        markup.push(event);
    }
    markup.trim_lines();
    markup.cut();
    markup.pieces
}

#[derive(Default)]
struct Markup {
    pieces: Vec<Piece>,
    text: String,
    length: usize,
    ended_lines: usize,
    looks: Vec<(usize, Look)>,
    spans: Vec<Span>,
    lists: Vec<Option<u64>>,
    cells: usize,
    fresh: bool,
}

impl Markup {
    fn push(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.open(tag),
            Event::End(tag) => self.close(tag),
            Event::Text(text)
            | Event::Html(text)
            | Event::InlineHtml(text)
            | Event::InlineMath(text)
            | Event::DisplayMath(text) => self.write(&text),
            Event::Code(text) => {
                self.begin(Look::Code);
                self.write(&text);
                self.finish();
            }
            Event::FootnoteReference(name) => self.write(&format!("[{name}]")),
            Event::SoftBreak => self.write(" "),
            Event::HardBreak => self.write("\n"),
            Event::Rule => {
                self.gap();
                self.write(RULE);
            }
            Event::TaskListMarker(done) => self.write(if done { DONE } else { TODO }),
        }
    }

    fn cut(&mut self) {
        let ended = self.trailing_lines();
        let open = std::mem::take(&mut self.looks);
        for (start, look) in open.iter().rev() {
            self.keep_span(*start, look.clone());
        }
        self.looks = open.into_iter().map(|(_, look)| (0, look)).collect();
        self.ended_lines = ended;
        self.length = 0;
        if !self.text.is_empty() {
            self.pieces.push(Piece {
                text: std::mem::take(&mut self.text),
                spans: std::mem::take(&mut self.spans),
            });
        }
    }

    fn begin(&mut self, look: Look) {
        self.looks.push((self.length, look));
    }

    fn finish(&mut self) {
        if let Some((start, look)) = self.looks.pop() {
            self.keep_span(start, look);
        }
    }

    fn keep_span(&mut self, start: usize, look: Look) {
        let end = self.length;
        if start < end {
            self.spans.push(Span { start, end, look });
        }
    }

    fn item(&mut self) {
        self.line();
        let depth = self.lists.len().saturating_sub(1);
        self.add(&INDENT.repeat(depth));
        let marker = match self.lists.last_mut() {
            Some(Some(number)) => {
                *number += 1;
                format!("{}. ", *number - 1)
            }
            _ => BULLET.to_owned(),
        };
        self.add(&marker);
        self.fresh = true;
    }

    fn write(&mut self, text: &str) {
        self.fresh = false;
        self.add(text);
    }

    fn add(&mut self, text: &str) {
        for ch in text.chars().filter(|ch| !matches!(ch, '\0' | '\r')) {
            self.text.push(ch);
            self.length += 1;
        }
    }

    fn gap(&mut self) {
        let wanted = if self.lists.is_empty() { 2 } else { 1 };
        if !self.fresh {
            self.breaks(wanted);
        }
    }

    fn line(&mut self) {
        self.breaks(1);
        self.fresh = false;
    }

    fn breaks(&mut self, wanted: usize) {
        if self.text.is_empty() && self.pieces.is_empty() {
            return;
        }
        for _ in self.trailing_lines()..wanted {
            self.add("\n");
        }
    }

    fn trailing_lines(&self) -> usize {
        let kept = self.text.trim_end_matches('\n').len();
        let lines = self.text.len() - kept;
        lines + if kept == 0 { self.ended_lines } else { 0 }
    }

    fn trim_lines(&mut self) {
        let kept = self.text.trim_end_matches('\n').len();
        self.length -= self.text.len() - kept;
        self.text.truncate(kept);
        let end = self.length;
        self.spans.retain_mut(|span| {
            span.end = span.end.min(end);
            span.start < span.end
        });
    }
}
