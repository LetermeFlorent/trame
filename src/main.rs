#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod fatal;
#[cfg(gnome_ui)]
mod gnome;
#[cfg(all(test, unix))]
#[path = "../tests/support/private_state.rs"]
mod private_state;
#[cfg(all(test, gnome_ui))]
#[path = "../tests/support/random.rs"]
mod random;

use std::error::Error;

use trame::host::{persist, program};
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
    if let Some(word) = trame::host::door::command::unknown_word(std::env::args_os().skip(1)) {
        eprintln!(
            "trame: {} is not known, no window opened. Use: trame [folder] or trame tab",
            word.to_string_lossy()
        );
        std::process::exit(2);
    }
    if let (Ok(program), Some(folder)) = (program::place(), persist::app_dir()) {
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
