use std::cell::RefCell;
use std::collections::BTreeSet;

use gtk::gdk;
use trame::theme::{Swatch, Theme};

use super::CLASS_PREFIX;

const HOVER: f32 = 0.92;
const PRESSED: f32 = 0.84;
const ACCENT: u8 = 2;
const ABOVE_LOOK: u32 = gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1;
const EDGE: &str = "inset -1px 0 alpha(currentColor, 0.12)";

#[derive(Clone, Copy)]
pub enum Paint {
    Avatar,
    Tint,
    Fill,
    Icon,
    Accent,
    TabFill,
    TabTint,
}

impl Paint {
    fn name(self) -> &'static str {
        match self {
            Self::Avatar => "swatch",
            Self::Tint => "tint",
            Self::Fill => "fill",
            Self::Icon => "icon",
            Self::Accent => "accent",
            Self::TabFill => "tabfill",
            Self::TabTint => "tabtint",
        }
    }
}

pub fn swatch_rule(theme: &Theme, swatch: Swatch, paint: Paint) -> (String, String) {
    let color = theme.swatch(swatch);
    let hex = |[r, g, b]: [u8; 3]| format!("{r:02x}{g:02x}{b:02x}");
    let fill = hex(color.to_rgb8());
    let ink = hex(color.ink().to_rgb8());
    let class = format!("{CLASS_PREFIX}{}-{fill}", paint.name());
    let layer = |color: String| format!("background-image: linear-gradient({color}, {color});");
    let tint = || format!("alpha(#{fill}, {})", theme.swatch_tint(swatch).a);
    let rule = match paint {
        Paint::Avatar => format!(".{class} > avatar {{ background: #{fill}; color: #{ink}; }}"),
        Paint::Tint => {
            format!("row.{class} {{ {} }}", layer(tint()))
        }
        Paint::Fill => {
            let solid = layer(format!("#{fill}"));
            let hover = layer(format!("shade(#{fill}, {HOVER})"));
            let pressed = layer(format!("shade(#{fill}, {PRESSED})"));
            format!(
                "row.{class} {{ {solid} color: #{ink}; }}\n\
                 row.{class}:hover {{ {hover} }}\n\
                 row.{class}:selected {{ {pressed} }}"
            )
        }
        Paint::Icon => format!(".{class} {{ color: #{fill}; }}"),
        Paint::Accent => {
            format!("tab.{class} {{ box-shadow: inset 0 {ACCENT}px #{fill}, {EDGE}; }}")
        }
        Paint::TabFill | Paint::TabTint => {
            let under = match paint {
                Paint::TabFill => format!("#{}", hex(theme.terminal_under(Some(swatch)).to_rgb8())),
                _ => tint(),
            };
            let line = format!("box-shadow: inset 0 {ACCENT}px #{fill}, {EDGE};");
            format!("tab.{class} {{ {line} {} }}", layer(under))
        }
    };
    (class, rule + "\n")
}

#[derive(Default)]
pub struct Swatches {
    provider: gtk::CssProvider,
    known: RefCell<BTreeSet<String>>,
    css: RefCell<String>,
}

impl Swatches {
    pub fn attach(&self, display: &gdk::Display) {
        gtk::style_context_add_provider_for_display(display, &self.provider, ABOVE_LOOK);
    }

    pub fn class_for(&self, theme: &Theme, swatch: Swatch, paint: Paint) -> String {
        let (class, rule) = swatch_rule(theme, swatch, paint);
        if self.known.borrow_mut().insert(class.clone()) {
            let mut css = self.css.borrow_mut();
            css.push_str(&rule);
            self.provider.load_from_string(&css);
        }
        class
    }
}
