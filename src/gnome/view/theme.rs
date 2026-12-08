use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, graphene};
use trame::theme::{Appearance, Rgba, Theme};

use super::TermView;

pub fn follow(view: &TermView) {
    let manager = adw::StyleManager::default();
    apply(view, manager.is_dark());
    let watched = view.downgrade();
    manager.connect_dark_notify(move |manager| {
        if let Some(view) = watched.upgrade()
            && view.imp().bound.borrow().is_none()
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

#[cfg(test)]
mod tests {
    use gtk::subclass::prelude::*;
    use trame::theme::Appearance;

    use crate::gnome::actions::tests::with_gtk;
    use crate::gnome::view::TermView;

    #[test]
    fn unbound_view_theme_matches_the_adwaita_chrome() {
        with_gtk(|| {
            let chrome = match adw::StyleManager::default().is_dark() {
                true => Appearance::Dark,
                false => Appearance::Light,
            };
            let view = TermView::new();
            assert_eq!(view.imp().theme.borrow().appearance, chrome);
        });
    }
}
