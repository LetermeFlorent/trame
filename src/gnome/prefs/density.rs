use std::cell::RefCell;

use gtk::gdk;
use trame::display::Density;

use crate::gnome::pixels::{css_px, display_scales};

thread_local! {
    static SPACING: RefCell<Option<(gtk::CssProvider, Density)>> = const { RefCell::new(None) };
}

pub fn density_css(density: Density, scales: &[f32]) -> String {
    let px = |value| css_px(value, scales);
    match density {
        Density::Compact => String::new(),
        Density::Spacious => format!(
            "overlay-split-view .navigation-sidebar > row {{ min-height: {}; margin: {} {}; }}\n\
tabbar > revealer > box {{ padding-top: {pad}; padding-bottom: {pad}; }}\n\
tabbar tab {{ min-height: {}; }}\n",
            px(44),
            px(2),
            px(6),
            px(40),
            pad = px(6),
        ),
    }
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
