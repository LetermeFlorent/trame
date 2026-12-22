#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod fatal;
#[cfg(gnome_ui)]
mod gnome;
#[cfg(all(test, unix))]
#[path = "../tests/support/private_state.rs"]
mod private_state;

use std::error::Error;

use trame::host::persist;
use trame::session::pty;

const LIVE_DIR: &str = "live";

fn main() {
    let mut args = std::env::args_os().skip(1);
    let flag = args.next();
    if flag
        .as_ref()
        .is_some_and(|flag| flag == trame::host::update::PROBE_FLAG)
    {
        return;
    }
    if flag.as_ref().is_some_and(|flag| flag == pty::KEEP_FLAG) {
        std::process::exit(pty::keep(args));
    }
    if flag
        .as_ref()
        .is_some_and(|flag| flag == trame::host::door::command::WORD)
    {
        std::process::exit(trame::host::door::command::run(args));
    }
    if let (Ok(program), Some(folder)) = (std::env::current_exe(), persist::app_dir()) {
        pty::keep_sessions(program, folder.join(LIVE_DIR));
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
