use gtk::prelude::*;
use gtk::{gdk, glib};
use trame::files::{ICON_SIZE, IconStore};
use trame::theme::Emblem;

pub use swatch::{Paint, Swatches};

pub(super) mod swatch;

const CLASS_PREFIX: &str = "trame-paint-";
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
