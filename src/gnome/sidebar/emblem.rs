use std::cell::RefCell;
use std::collections::BTreeSet;

use gtk::prelude::*;
use gtk::{gdk, glib};
use trame::files::{ICON_SIZE, IconStore};
use trame::theme::{Emblem, Swatch, Theme};

const CLASS_PREFIX: &str = "trame-paint-";
const HOVER: f32 = 0.92;
const PRESSED: f32 = 0.84;
const ACCENT: u8 = 2;
const COVER: u16 = 999;
const FALLBACK_ICON: &str = "view-grid-symbolic";
const RGBA_BYTES: usize = 4;

pub fn icon_name(emblem: Emblem) -> Option<&'static str> {
    Some(match emblem {
        Emblem::Grid => FALLBACK_ICON,
        Emblem::Terminal => "utilities-terminal-symbolic",
        Emblem::Folder => "folder-symbolic",
        Emblem::Code => "applications-engineering-symbolic",
        Emblem::Server => "network-server-symbolic",
        Emblem::Globe => "web-browser-symbolic",
        Emblem::Database => "drive-harddisk-symbolic",
        Emblem::Gear => "applications-system-symbolic",
        Emblem::Letters(_) | Emblem::Image(_) => return None,
    })
}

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
    let rule = match paint {
        Paint::Avatar => format!(".{class} > avatar {{ background: #{fill}; color: #{ink}; }}"),
        Paint::Tint => {
            let tint = layer(format!("alpha(#{fill}, {})", theme.swatch_tint(swatch).a));
            format!("row.{class} {{ {tint} }}")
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
        Paint::Icon => format!("image.{class} {{ color: #{fill}; }}"),
        Paint::Accent => format!("tab.{class} {{ box-shadow: inset 0 {ACCENT}px #{fill}; }}"),
        Paint::TabFill | Paint::TabTint => {
            let under = match paint {
                Paint::TabFill => format!("#{}", hex(theme.terminal_under(Some(swatch)).to_rgb8())),
                _ => format!("alpha(#{fill}, {})", theme.swatch_tint(swatch).a),
            };
            let accent = format!("inset 0 {ACCENT}px #{fill}");
            format!("tab.{class} {{ box-shadow: {accent}, inset 0 0 0 {COVER}px {under}; }}")
        }
    };
    (class, rule + "\n")
}

pub fn show(avatar: &adw::Avatar, emblem: Emblem, icons: &IconStore) {
    let texture = match emblem {
        Emblem::Image(id) => icons.pixels(id).map(texture_of),
        _ => None,
    };
    avatar.set_custom_image(texture.as_ref());
    avatar.set_show_initials(matches!(emblem, Emblem::Letters(_)));
    if let Emblem::Letters(letters) = emblem {
        avatar.set_text(Some(&letters.to_string()));
    }
    avatar.set_icon_name(Some(icon_name(emblem).unwrap_or(FALLBACK_ICON)));
}

pub fn restyle(widget: &impl IsA<gtk::Widget>, class: Option<&str>) {
    for old in widget.css_classes() {
        if old.starts_with(CLASS_PREFIX) && Some(old.as_str()) != class {
            widget.remove_css_class(&old);
        }
    }
    if let Some(class) = class.filter(|c| !widget.has_css_class(c)) {
        widget.add_css_class(class);
    }
}

fn texture_of(pixels: &[u8]) -> gdk::MemoryTexture {
    let side = ICON_SIZE as usize;
    gdk::MemoryTexture::new(
        side as i32,
        side as i32,
        gdk::MemoryFormat::R8g8b8a8,
        &glib::Bytes::from(pixels),
        side * RGBA_BYTES,
    )
}

#[derive(Default)]
pub struct Swatches {
    provider: gtk::CssProvider,
    known: RefCell<BTreeSet<String>>,
    css: RefCell<String>,
}

impl Swatches {
    pub fn attach(&self, display: &gdk::Display) {
        gtk::style_context_add_provider_for_display(
            display,
            &self.provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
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
