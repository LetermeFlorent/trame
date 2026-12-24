use crate::session::pty::valid_tab;
use crate::theme::Swatch;

const TAB: &str = "tab\n";
const NAME: &str = "name";
const COLOR: &str = "color";
const FILL: &str = "fill";
const NO_COLOR: [&str; 3] = ["", "none", "auto"];
pub const LONGEST_NAME: usize = 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabChange {
    pub tab: String,
    pub name: Option<String>,
    pub color: Option<Option<Swatch>>,
    pub fill: Option<bool>,
}

impl TabChange {
    pub fn message(&self) -> String {
        let mut message = format!("{TAB}{}\n", self.tab);
        if let Some(name) = &self.name {
            message.push_str(&format!("{NAME} {}\n", shown_name(name)));
        }
        if let Some(color) = self.color {
            let color = color.map(String::from).unwrap_or_default();
            message.push_str(&format!("{COLOR} {color}\n"));
        }
        if let Some(fill) = self.fill {
            message.push_str(&format!("{FILL} {}\n", if fill { "on" } else { "off" }));
        }
        message
    }

    pub fn heard(message: &str) -> Option<Self> {
        let (tab, lines) = message.strip_prefix(TAB)?.split_once('\n')?;
        let mut change = Self {
            tab: valid_tab(tab).then(|| tab.to_owned())?,
            name: None,
            color: None,
            fill: None,
        };
        for line in lines.lines() {
            match line.split_once(' ')? {
                (NAME, name) => change.name = Some(shown_name(name)),
                (COLOR, color) => change.color = Some(shown_color(color)?),
                (FILL, fill) => change.fill = Some(shown_fill(fill)?),
                _ => return None,
            }
        }
        change.asks().then_some(change)
    }

    pub fn asks(&self) -> bool {
        self.name.is_some() || self.color.is_some() || self.fill.is_some()
    }
}

pub fn shown_name(name: &str) -> String {
    let spaced: String = name
        .chars()
        .filter(|ch| !steers_text(*ch))
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let words: Vec<&str> = spaced.split_whitespace().collect();
    let short: String = words.join(" ").chars().take(LONGEST_NAME).collect();
    short.trim_end().to_owned()
}

pub fn shown_color(color: &str) -> Option<Option<Swatch>> {
    let color = color.trim().to_lowercase();
    if NO_COLOR.contains(&color.as_str()) {
        return Some(None);
    }
    Swatch::parse(&color).map(Some)
}

pub fn shown_fill(fill: &str) -> Option<bool> {
    match fill.trim().to_lowercase().as_str() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

fn steers_text(ch: char) -> bool {
    matches!(ch, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
