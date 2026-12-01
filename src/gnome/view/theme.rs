use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, graphene};
use trame::theme::{Appearance, Rgba, Theme};

use super::TermView;

pub fn follow(view: &TermView) {
    let manager = adw::StyleManager::default();
    let dark = !manager.system_supports_color_schemes() || manager.is_dark();
    apply(view, dark);
    let watched = view.downgrade();
    manager.connect_dark_notify(move |manager| {
        if let Some(view) = watched.upgrade()
            && view.imp().bound.borrow().is_none()
            && manager.system_supports_color_schemes()
        {
            apply(&view, manager.is_dark());
        }
    });
}

fn apply(view: &TermView, dark: bool) {
    let appearance = if dark {
        Appearance::Dark
    } else {
        Appearance::Light
    };
    apply_theme(view, Theme::new(appearance));
}

pub fn apply_theme(view: &TermView, theme: Theme) {
    let imp = view.imp();
    if *imp.theme.borrow() == theme {
        return;
    }
    if let Some(changed) = imp.theme_changed.borrow().as_ref() {
        changed(&theme);
    }
    imp.theme.replace(theme);
    report(view);
    view.queue_draw();
}

pub fn report(view: &TermView) {
    let colors = dressed(view).reported_colors();
    super::live::with_terminal(view, |_, terminal, _| {
        terminal.screen_mut().set_reported_colors(colors);
    });
}

pub fn dressed(view: &TermView) -> Theme {
    let imp = view.imp();
    imp.look.borrow().dress(&imp.theme.borrow())
}

pub fn rgba(color: Rgba) -> gdk::RGBA {
    gdk::RGBA::new(color.r, color.g, color.b, color.a)
}

pub fn fill(snapshot: &gtk::Snapshot, color: Rgba, area: graphene::Rect) {
    snapshot.append_color(&rgba(color), &area);
}
