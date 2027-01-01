use crate::session::pty::valid_tab;
use crate::theme::{Emblem, Letters, Swatch};
use crate::workspace::clean_rerun;

const TAB: &str = "tab\n";
const NAME: &str = "name";
const COLOR: &str = "color";
const FILL: &str = "fill";
const ICON: &str = "icon";
const ASK: &str = "ask";
const RERUN: &str = "rerun";
const NOTHING: [&str; 3] = ["", "none", "auto"];
const ANSWERED: [&str; 3] = ["", "none", "off"];
pub const LONGEST_NAME: usize = 60;
pub const LONGEST_QUESTION: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabChange {
    pub tab: String,
    pub name: Option<String>,
    pub color: Option<Option<Swatch>>,
    pub fill: Option<bool>,
    pub icon: Option<Option<Emblem>>,
    pub ask: Option<Option<String>>,
    pub rerun: Option<Option<String>>,
}

impl TabChange {
    pub fn message(&self) -> String {
        let mut message = format!("{TAB}{}\n", self.tab);
        let mut line = |word: &str, value: &str| message.push_str(&format!("{word} {value}\n"));
        if let Some(name) = &self.name {
            line(NAME, &shown_name(name));
        }
        if let Some(color) = self.color {
            line(COLOR, &color.map(String::from).unwrap_or_default());
        }
        if let Some(fill) = self.fill {
            line(FILL, if fill { "on" } else { "off" });
        }
        if let Some(icon) = self.icon {
            line(ICON, &icon.map(String::from).unwrap_or_default());
        }
        if let Some(ask) = &self.ask {
            line(ASK, ask.as_deref().unwrap_or_default());
        }
        if let Some(rerun) = &self.rerun {
            line(RERUN, rerun.as_deref().unwrap_or_default());
        }
        message
    }

    pub fn heard(message: &str) -> Option<Self> {
        let (tab, lines) = message.strip_prefix(TAB)?.split_once('\n')?;
        let mut change = Self {
            tab: valid_tab(tab).then(|| tab.to_owned())?,
            ..Self::default()
        };
        for line in lines.lines() {
            match line.split_once(' ')? {
                (NAME, name) => change.name = Some(shown_name(name)),
                (COLOR, color) => change.color = Some(shown_color(color)?),
                (FILL, fill) => change.fill = Some(shown_fill(fill)?),
                (ICON, icon) => change.icon = Some(shown_icon(icon)?),
                (ASK, ask) => change.ask = Some(shown_question(ask)),
                (RERUN, line) => change.rerun = Some(typed_rerun(line)?),
                _ => return None,
            }
        }
        change.asks().then_some(change)
    }

    pub fn asks(&self) -> bool {
        let blank = Self {
            tab: self.tab.clone(),
            ..Self::default()
        };
        *self != blank
    }
}

pub fn shown_name(name: &str) -> String {
    one_line(name, LONGEST_NAME)
}

pub fn shown_question(text: &str) -> Option<String> {
    let text = one_line(text, LONGEST_QUESTION);
    (!ANSWERED.contains(&text.to_lowercase().as_str())).then_some(text)
}

pub fn shown_color(color: &str) -> Option<Option<Swatch>> {
    let color = color.trim().to_lowercase();
    if NOTHING.contains(&color.as_str()) {
        return Some(None);
    }
    Swatch::parse(&color).map(Some)
}

pub fn shown_icon(icon: &str) -> Option<Option<Emblem>> {
    let icon = icon.trim();
    if NOTHING.contains(&icon.to_lowercase().as_str()) {
        return Some(None);
    }
    if icon.chars().any(steers_text) {
        return None;
    }
    let known = Emblem::parse(&icon.to_lowercase()).filter(|known| Emblem::ALL.contains(known));
    let letters = || Letters::parse(icon.strip_prefix("letters:").unwrap_or(icon));
    known.or_else(|| letters().map(Emblem::Letters)).map(Some)
}

pub fn shown_fill(fill: &str) -> Option<bool> {
    match fill.trim().to_lowercase().as_str() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

pub fn typed_rerun(line: &str) -> Option<Option<String>> {
    if line.is_empty() {
        return Some(None);
    }
    clean_rerun(line).map(Some)
}

fn one_line(text: &str, longest: usize) -> String {
    let spaced: String = text
        .chars()
        .filter(|ch| !steers_text(*ch))
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let words: Vec<&str> = spaced.split_whitespace().collect();
    let short: String = words.join(" ").chars().take(longest).collect();
    short.trim_end().to_owned()
}

fn steers_text(ch: char) -> bool {
    matches!(ch, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
