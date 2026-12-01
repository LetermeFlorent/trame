use std::cell::RefCell;

use gtk::gdk;
use trame::display::Density;

const SPACIOUS_CSS: &str = "overlay-split-view .navigation-sidebar > row { min-height: 44px; margin: 2px 6px; }\n\
tabbar > revealer > box { padding-top: 6px; padding-bottom: 6px; }\n\
tabbar tab { min-height: 40px; }\n";

thread_local! {
    static SPACING: RefCell<Option<(gtk::CssProvider, Density)>> = const { RefCell::new(None) };
}

pub fn density_css(density: Density) -> &'static str {
    match density {
        Density::Compact => "",
        Density::Spacious => SPACIOUS_CSS,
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
        provider.load_from_string(density_css(density));
        *kept = Some((provider, density));
    });
}
