use pulldown_cmark::{HeadingLevel, Tag, TagEnd};

use super::{CELL_GAP, INDENT, Look, Markup};

impl Markup {
    pub(super) fn open(&mut self, tag: Tag) {
        match tag {
            Tag::Heading { level, .. } => {
                self.gap();
                self.begin(Look::Heading(heading_rank(level)));
            }
            Tag::BlockQuote(_) => {
                self.gap();
                self.begin(Look::Italic);
                self.fresh = true;
            }
            Tag::CodeBlock(_) => {
                self.gap();
                self.begin(Look::Code);
            }
            Tag::List(start) => {
                self.gap();
                self.lists.push(start);
            }
            Tag::Item => self.item(),
            Tag::FootnoteDefinition(name) => {
                self.gap();
                self.write(&format!("[{name}] "));
                self.fresh = true;
            }
            Tag::DefinitionListTitle => {
                self.gap();
                self.begin(Look::Bold);
            }
            Tag::DefinitionListDefinition => {
                self.line();
                self.add(INDENT);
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
                    self.begin(Look::Bold);
                }
            }
            Tag::TableCell => {
                if self.cells > 0 {
                    self.add(CELL_GAP);
                }
                self.cells += 1;
            }
            Tag::Emphasis | Tag::Image { .. } => self.begin(Look::Italic),
            Tag::Strong => self.begin(Look::Bold),
            Tag::Strikethrough => self.begin(Look::Strike),
            Tag::Superscript => self.begin(Look::Raised),
            Tag::Subscript => self.begin(Look::Lowered),
            Tag::Link { dest_url, .. } => {
                self.begin(Look::Link(dest_url.into_string()));
            }
            _ => self.gap(),
        }
    }

    pub(super) fn close(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::CodeBlock => {
                self.trim_lines();
                self.finish();
            }
            TagEnd::List(_) => {
                self.lists.pop();
            }
            TagEnd::Heading(_)
            | TagEnd::BlockQuote(_)
            | TagEnd::Emphasis
            | TagEnd::Image
            | TagEnd::TableHead
            | TagEnd::DefinitionListTitle
            | TagEnd::Strong
            | TagEnd::Strikethrough
            | TagEnd::Superscript
            | TagEnd::Subscript
            | TagEnd::Link => self.finish(),
            _ => {}
        }
    }
}

fn heading_rank(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        _ => 4,
    }
}
