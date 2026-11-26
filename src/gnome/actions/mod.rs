mod commands;
mod menus;
mod targets;
#[cfg(test)]
pub(crate) mod tests;

use std::cell::RefCell;
use std::rc::Weak;

use adw::prelude::*;
use gtk::gio;

use super::APP_ID;
use super::fleet::Fleet;

pub use commands::{bind_accels, install_commands};
pub use menus::{instance_menu, pane_menu, tab_menu};
pub use targets::install_window;

type App = adw::Application;

pub fn install_app(app: &App, fleet: &Weak<RefCell<Fleet>>) {
    let opener = fleet.clone();
    let new_window = gio::ActionEntry::builder("new-window")
        .activate(move |_: &App, _, _| {
            if let Some(f) = opener.upgrade() {
                f.borrow_mut().open_another(None);
            }
        })
        .build();
    let preferences = gio::ActionEntry::builder("preferences")
        .activate(|app: &App, _, _| show_window_action(app, "win.preferences"))
        .build();
    let shortcuts = gio::ActionEntry::builder("shortcuts")
        .activate(|app: &App, _, _| show_window_action(app, "win.shortcuts"))
        .build();
    let about = gio::ActionEntry::builder("about")
        .activate(|app: &App, _, _| show_about(app))
        .build();
    app.add_action_entries([new_window, preferences, shortcuts, about]);
}

fn show_window_action(app: &App, name: &str) {
    if let Some(window) = app.active_window() {
        let _ = window.activate_action(name, None);
    }
}

fn show_about(app: &App) {
    let dialog = adw::AboutDialog::builder()
        .application_name(env!("CARGO_PKG_NAME"))
        .application_icon(APP_ID)
        .version(env!("CARGO_PKG_VERSION"))
        .comments(env!("CARGO_PKG_DESCRIPTION"))
        .website(env!("CARGO_PKG_HOMEPAGE"))
        .issue_url(concat!(env!("CARGO_PKG_REPOSITORY"), "/issues"))
        .license_type(gtk::License::MitX11)
        .build();
    dialog.present(app.active_window().as_ref());
}
