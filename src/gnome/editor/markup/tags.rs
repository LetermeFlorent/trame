use pulldown_cmark::{HeadingLevel, Tag, TagEnd};

use super::{CELL_GAP, INDENT, Markup, escape};

impl Markup {
    pub(super) fn open(&mut self, tag: Tag) {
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

    pub(super) fn close(&mut self, tag: TagEnd) {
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
}

fn heading_size(level: HeadingLevel) -> &'static str {
    match level {
        HeadingLevel::H1 => "xx-large",
        HeadingLevel::H2 => "x-large",
        HeadingLevel::H3 => "large",
        _ => "medium",
    }
}
