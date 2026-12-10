mod elf;
mod look;
mod palette;
mod settings;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, gio, glib};
use trame::term::ReportedColors;
use trame::theme::Theme;

use super::TermView;
use crate::gnome::pixels::{css_px, display_scales};
pub use look::Look;

const PROFILES_PATH: &str = "/org/gnome/Ptyxis/Profiles/";
const PADDED_CLASS: &str = "ptyxis-padded";
const PADDING: [i32; 4] = [7, 6, 4, 6];

fn padding_css(scales: &[f32]) -> String {
    let [top, right, bottom, left] = PADDING.map(|value| css_px(value, scales));
    format!(".ptyxis-padded {{ padding: {top} {right} {bottom} {left}; }}")
}

pub fn profile_path(uuid: &str) -> Option<String> {
    let valid = !uuid.is_empty() && uuid.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    valid.then(|| format!("{PROFILES_PATH}{uuid}/"))
}

#[derive(Default)]
struct Shared {
    look: Option<Look>,
    settings: Vec<gio::Settings>,
    views: Vec<glib::WeakRef<TermView>>,
}

thread_local! {
    static SHARED: RefCell<Shared> = RefCell::default();
}

pub fn current() -> Look {
    if let Some(look) = SHARED.with_borrow(|shared| shared.look.clone()) {
        return look;
    }
    let (look, settings) = settings::load(&|settings: &gio::Settings, key: &str| {
        settings.connect_changed(Some(key), |_, _| refresh());
    });
    SHARED.with_borrow_mut(|shared| {
        shared.look = Some(look.clone());
        shared.settings = settings;
    });
    look
}

pub fn reported(theme: &Theme) -> ReportedColors {
    current().dress(theme).reported_colors()
}

pub fn follow(view: &TermView) {
    install_padding();
    SHARED.with_borrow_mut(|shared| {
        shared.views.retain(|weak| weak.upgrade().is_some());
        shared.views.push(view.downgrade());
    });
    apply(view, current());
}

fn refresh() {
    let old = SHARED.with_borrow_mut(|shared| {
        shared.look = None;
        std::mem::take(&mut shared.settings)
    });
    let look = current();
    let views = SHARED.with_borrow(|shared| shared.views.clone());
    for view in views.iter().filter_map(glib::WeakRef::upgrade) {
        apply(&view, look.clone());
    }
    drop(old);
}

fn apply(view: &TermView, look: Look) {
    let imp = view.imp();
    if look.padded {
        view.add_css_class(PADDED_CLASS);
    } else {
        view.remove_css_class(PADDED_CLASS);
    }
    if *imp.look.borrow() != look {
        imp.look.replace(look);
        imp.metrics.replace(None);
        super::theme::report(view);
        view.queue_resize();
        view.queue_draw();
    }
}

fn install_padding() {
    thread_local! {
        static INSTALLED: Cell<bool> = const { Cell::new(false) };
    }
    if INSTALLED.get() {
        return;
    }
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    provider.load_from_string(&padding_css(&display_scales(&display)));
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    INSTALLED.set(true);
}
