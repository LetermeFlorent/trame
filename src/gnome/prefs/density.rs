use std::cell::RefCell;

use gtk::gdk;
use trame::display::Density;

use crate::gnome::pixels::{css_px, display_scales};

thread_local! {
    static SPACING: RefCell<Option<(gtk::CssProvider, Density)>> = const { RefCell::new(None) };
}

const LOOK: &str = include_str!("look.css");
const SIZES: [(&str, i32, i32); 9] = [
    ("$tab", 28, 36),
    ("$pad", 4, 8),
    ("$small", 20, 24),
    ("$button", 24, 32),
    ("$head", 36, 48),
    ("$row", 28, 40),
    ("$side", 8, 12),
    ("$gap", 12, 24),
    ("$field", 36, 48),
];

pub fn density_css(density: Density, scales: &[f32]) -> String {
    SIZES
        .iter()
        .fold(LOOK.to_owned(), |css, &(name, compact, spacious)| {
            let size = match density {
                Density::Compact => compact,
                Density::Spacious => spacious,
            };
            css.replace(name, &css_px(size, scales))
        })
}

pub fn apply(density: Density) {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    SPACING.with_borrow_mut(|kept| {
        if kept.as_ref().is_some_and(|(_, shown)| *shown == density) {
            return;
        }
        let provider = kept
            .take()
            .map(|(provider, _)| provider)
            .unwrap_or_else(|| {
                let provider = gtk::CssProvider::new();
                gtk::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );
                provider
            });
        provider.load_from_string(&density_css(density, &display_scales(&display)));
        *kept = Some((provider, density));
    });
}
