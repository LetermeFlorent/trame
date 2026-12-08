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

pub fn preview_part(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let end = (0..=max)
        .rev()
        .find(|at| text.is_char_boundary(*at))
        .unwrap_or(0);
    let cut = &text[..end];
    cut.rfind('\n').map_or(cut, |line| &cut[..line])
}

pub fn pango_markup(markdown: &str) -> String {
    let mut markup = Markup::default();
    for event in Parser::new_ext(markdown, OPTIONS) {
        markup.push(event);
    }
    markup
        .text
        .truncate(markup.text.trim_end_matches('\n').len());
    markup.text
}

#[derive(Default)]
struct Markup {
    text: String,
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
            | Event::DisplayMath(text) => self.write(&escape(&text)),
            Event::Code(text) => self.write(&format!("<tt>{}</tt>", escape(&text))),
            Event::FootnoteReference(name) => self.write(&format!("[{}]", escape(&name))),
            Event::SoftBreak => self.write(" "),
            Event::HardBreak => self.write("\n"),
            Event::Rule => {
                self.gap();
                self.write(RULE);
            }
            Event::TaskListMarker(done) => self.write(if done { DONE } else { TODO }),
        }
    }

    fn item(&mut self) {
        self.line();
        let depth = self.lists.len().saturating_sub(1);
        self.text.push_str(&INDENT.repeat(depth));
        let marker = match self.lists.last_mut() {
            Some(Some(number)) => {
                *number += 1;
                format!("{}. ", *number - 1)
            }
            _ => BULLET.to_owned(),
        };
        self.text.push_str(&marker);
        self.fresh = true;
    }

    fn write(&mut self, text: &str) {
        self.fresh = false;
        self.text.push_str(text);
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
        if self.text.is_empty() {
            return;
        }
        let have = self.text.chars().rev().take_while(|c| *c == '\n').count();
        for _ in have..wanted {
            self.text.push('\n');
        }
    }
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(c),
        }
    }
    escaped
}
