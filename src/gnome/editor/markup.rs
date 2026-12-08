use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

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

    fn open(&mut self, tag: Tag) {
        match tag {
            Tag::Heading { level, .. } => {
                self.gap();
                self.text.push_str(&format!(
                    "<span weight=\"bold\" size=\"{}\">",
                    heading_size(level)
                ));
            }
            Tag::BlockQuote(_) => {
                self.gap();
                self.text.push_str("<i>");
                self.fresh = true;
            }
            Tag::CodeBlock(_) => {
                self.gap();
                self.text.push_str("<tt>");
            }
            Tag::List(start) => {
                self.gap();
                self.lists.push(start);
            }
            Tag::Item => self.item(),
            Tag::FootnoteDefinition(name) => {
                self.gap();
                self.write(&format!("[{}] ", escape(&name)));
                self.fresh = true;
            }
            Tag::DefinitionListTitle => {
                self.gap();
                self.text.push_str("<b>");
            }
            Tag::DefinitionListDefinition => {
                self.line();
                self.text.push_str(INDENT);
                self.fresh = true;
            }
            _ => self.open_inline(tag),
        }
    }

    fn open_inline(&mut self, tag: Tag) {
        match tag {
            Tag::TableHead | Tag::TableRow => {
                self.line();
                self.cells = 0;
                if matches!(tag, Tag::TableHead) {
                    self.text.push_str("<b>");
                }
            }
            Tag::TableCell => {
                if self.cells > 0 {
                    self.text.push_str(CELL_GAP);
                }
                self.cells += 1;
            }
            Tag::Emphasis | Tag::Image { .. } => self.text.push_str("<i>"),
            Tag::Strong => self.text.push_str("<b>"),
            Tag::Strikethrough => self.text.push_str("<s>"),
            Tag::Superscript => self.text.push_str("<sup>"),
            Tag::Subscript => self.text.push_str("<sub>"),
            Tag::Link { dest_url, .. } => {
                self.text
                    .push_str(&format!("<a href=\"{}\">", escape(&dest_url)));
            }
            _ => self.gap(),
        }
    }

    fn close(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Heading(_) => self.text.push_str("</span>"),
            TagEnd::BlockQuote(_) | TagEnd::Emphasis | TagEnd::Image => self.text.push_str("</i>"),
            TagEnd::CodeBlock => {
                self.text.truncate(self.text.trim_end_matches('\n').len());
                self.text.push_str("</tt>");
            }
            TagEnd::List(_) => {
                self.lists.pop();
            }
            TagEnd::TableHead | TagEnd::DefinitionListTitle | TagEnd::Strong => {
                self.text.push_str("</b>");
            }
            TagEnd::Strikethrough => self.text.push_str("</s>"),
            TagEnd::Superscript => self.text.push_str("</sup>"),
            TagEnd::Subscript => self.text.push_str("</sub>"),
            TagEnd::Link => self.text.push_str("</a>"),
            _ => {}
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

fn heading_size(level: HeadingLevel) -> &'static str {
    match level {
        HeadingLevel::H1 => "xx-large",
        HeadingLevel::H2 => "x-large",
        HeadingLevel::H3 => "large",
        _ => "medium",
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
