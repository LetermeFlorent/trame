#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod fatal;
#[cfg(gnome_ui)]
mod gnome;
#[cfg(all(test, unix))]
#[path = "../tests/support/private_state.rs"]
mod private_state;

use std::error::Error;

fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|flag| flag == trame::host::update::PROBE_FLAG)
    {
        return;
    }
    if let Err(error) = start() {
        let strings = trame::locale::system_language().strings();
        fatal::report(&format!("{}: {error}", strings.could_not_start));
        std::process::exit(1);
    }
}

#[cfg(gnome_ui)]
fn start() -> Result<(), Box<dyn Error>> {
    if gnome::wanted() {
        gnome::run()
    } else {
        app::run()
    }
}

#[cfg(not(gnome_ui))]
fn start() -> Result<(), Box<dyn Error>> {
    app::run()
}
