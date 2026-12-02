mod elf;
mod palette;
mod settings;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, gio, glib};
use trame::term::{CursorShape, ReportedColors};
use trame::theme::{Appearance, Rgba, Theme};

use super::TermView;
use palette::Faces;

const SYSTEM_FONT: &str = "Monospace 11";
const PROFILES_PATH: &str = "/org/gnome/Ptyxis/Profiles/";
const PADDED_CLASS: &str = "ptyxis-padded";
const PADDING_CSS: &str = ".ptyxis-padded { padding: 7px 6px 4px 6px; }";

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub faces: Faces,
    pub font: String,
    pub text_scale: f32,
    pub opacity: f32,
    pub bold_is_bright: bool,
    pub cell_scale: (f32, f32),
    pub cursor: CursorShape,
    pub padded: bool,
    pub style: Option<Appearance>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            faces: palette::gnome(),
            font: SYSTEM_FONT.into(),
            text_scale: 1.0,
            opacity: 1.0,
            bold_is_bright: false,
            cell_scale: (1.0, 1.0),
            cursor: CursorShape::Block,
            padded: true,
            style: None,
        }
    }
}

impl Look {
    pub fn dress(&self, theme: &Theme) -> Theme {
        let appearance = self.style.unwrap_or(theme.appearance);
        let face = match appearance {
            Appearance::Dark => &self.faces.dark,
            Appearance::Light => &self.faces.light,
        };
        let plain = Theme::new(theme.appearance).terminal;
        let (back, tinted) = (face.background, theme.terminal);
        let shift = |own: f32, wanted: f32, base: f32| (own + (wanted - base)).clamp(0.0, 1.0);
        Theme {
            terminal: Rgba::new(
                shift(back.r, tinted.r, plain.r),
                shift(back.g, tinted.g, plain.g),
                shift(back.b, tinted.b, plain.b),
                self.opacity,
            ),
            foreground: face.foreground,
            accent: face.cursor.unwrap_or(face.foreground),
            ansi: face.ansi,
            appearance,
            ..theme.clone()
        }
    }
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
    provider.load_from_string(PADDING_CSS);
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    INSTALLED.set(true);
}
