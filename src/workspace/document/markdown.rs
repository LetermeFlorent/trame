use std::path::Path;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

const OPTIONS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_TASKLISTS);
const BULLET: &str = "• ";
const CELL_GAP: &str = "  |  ";
const DONE: &str = "[x] ";
const TODO: &str = "[ ] ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Heading(u8),
    Text,
    Code,
    Quote,
    Rule,
    Blank,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewLine {
    pub kind: LineKind,
    pub indent: usize,
    pub text: String,
}

pub fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"))
}

pub fn preview(markdown: &str) -> Vec<PreviewLine> {
    let mut lines = Lines::default();
    for event in Parser::new_ext(markdown, OPTIONS) {
        lines.push(event);
    }
    lines.flush();
    while lines
        .done
        .last()
        .is_some_and(|line| line.kind == LineKind::Blank)
    {
        lines.done.pop();
    }
    lines.done
}

#[derive(Default)]
struct Lines {
    done: Vec<PreviewLine>,
    text: String,
    heading: Option<u8>,
    lists: Vec<Option<u64>>,
    quotes: usize,
    code: bool,
    cells: usize,
}

impl Lines {
    fn push(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.open(tag),
            Event::End(tag) => self.close(tag),
            Event::Text(text) if self.code => self.code_text(&text),
            Event::Text(text)
            | Event::Code(text)
            | Event::Html(text)
            | Event::InlineHtml(text)
            | Event::InlineMath(text)
            | Event::DisplayMath(text) => self.text.push_str(&text.replace('\n', " ")),
            Event::FootnoteReference(name) => self.text.push_str(&format!("[{name}]")),
            Event::SoftBreak => self.text.push(' '),
            Event::HardBreak => self.flush(),
            Event::Rule => {
                self.gap();
                self.line(LineKind::Rule, String::new());
            }
            Event::TaskListMarker(done) => self.text.push_str(if done { DONE } else { TODO }),
        }
    }

    fn open(&mut self, tag: Tag) {
        match tag {
            Tag::Heading { level, .. } => {
                self.gap();
                self.heading = Some(heading_level(level));
            }
            Tag::BlockQuote(_) => {
                self.gap();
                self.quotes += 1;
            }
            Tag::CodeBlock(_) => {
                self.gap();
                self.code = true;
            }
            Tag::List(start) => {
                if self.lists.is_empty() {
                    self.gap();
                }
                self.flush();
                self.lists.push(start);
            }
            Tag::Item => self.item(),
            Tag::TableHead | Tag::TableRow => {
                self.flush();
                self.cells = 0;
            }
            Tag::TableCell => {
                if self.cells > 0 {
                    self.text.push_str(CELL_GAP);
                }
                self.cells += 1;
            }
            Tag::Paragraph if !self.lists.is_empty() => {}
            Tag::Paragraph | Tag::Table(_) | Tag::FootnoteDefinition(_) => self.gap(),
            _ => {}
        }
    }

    fn close(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Heading(_) => {
                self.flush();
                self.heading = None;
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quotes = self.quotes.saturating_sub(1);
            }
            TagEnd::CodeBlock => {
                self.flush();
                self.code = false;
            }
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
            }
            TagEnd::Paragraph | TagEnd::Item | TagEnd::TableHead | TagEnd::TableRow => self.flush(),
            _ => {}
        }
    }

    fn item(&mut self) {
        self.flush();
        let marker = match self.lists.last_mut() {
            Some(Some(number)) => {
                *number += 1;
                format!("{}. ", *number - 1)
            }
            _ => BULLET.to_owned(),
        };
        self.text.push_str(&marker);
    }

    fn code_text(&mut self, text: &str) {
        for (index, part) in text.split('\n').enumerate() {
            if index > 0 {
                let done = std::mem::take(&mut self.text);
                self.line(LineKind::Code, done);
            }
            self.text.push_str(part);
        }
    }

    fn gap(&mut self) {
        self.flush();
        if self
            .done
            .last()
            .is_some_and(|line| line.kind != LineKind::Blank)
        {
            self.done.push(PreviewLine {
                kind: LineKind::Blank,
                indent: 0,
                text: String::new(),
            });
        }
    }

    fn flush(&mut self) {
        if self.text.trim().is_empty() {
            self.text.clear();
            return;
        }
        let kind = match (self.heading, self.code, self.quotes) {
            (Some(level), _, _) => LineKind::Heading(level),
            (None, true, _) => LineKind::Code,
            (None, false, 0) => LineKind::Text,
            (None, false, _) => LineKind::Quote,
        };
        let text = std::mem::take(&mut self.text);
        self.line(kind, text);
    }

    fn line(&mut self, kind: LineKind, text: String) {
        let indent = self.lists.len().saturating_sub(1) + self.quotes;
        self.done.push(PreviewLine { kind, indent, text });
    }
}

fn heading_level(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}
