use std::cell::RefCell;
use std::collections::BTreeSet;

use gtk::{gdk, glib};
use trame::files::{ICON_SIZE, IconStore};
use trame::theme::{Emblem, Swatch, Theme};

const CLASS_PREFIX: &str = "trame-swatch-";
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

pub fn swatch_rule(theme: &Theme, swatch: Swatch) -> (String, String) {
    let color = theme.swatch(swatch);
    let hex = |[r, g, b]: [u8; 3]| format!("{r:02x}{g:02x}{b:02x}");
    let fill = hex(color.to_rgb8());
    let ink = hex(color.ink().to_rgb8());
    let class = format!("{CLASS_PREFIX}{fill}");
    let rule = format!("avatar.{class} {{ background-color: #{fill}; color: #{ink}; }}\n");
    (class, rule)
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

    pub fn class_for(&self, theme: &Theme, swatch: Swatch) -> String {
        let (class, rule) = swatch_rule(theme, swatch);
        if self.known.borrow_mut().insert(class.clone()) {
            let mut css = self.css.borrow_mut();
            css.push_str(&rule);
            self.provider.load_from_string(&css);
        }
        class
    }
}
