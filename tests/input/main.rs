mod field;
mod keys;
mod mouse;
mod paste;
#[cfg(unix)]
#[path = "../support/private_state.rs"]
mod private_state;
mod selection;
mod shortcuts;
mod wheel;

use trame::term::Modes;
use winit::keyboard::Key;

pub fn modes(enabled: &[Modes]) -> Modes {
    let mut modes = Modes::default();
    for flag in enabled {
        modes.set(*flag, true);
    }
    modes
}

pub fn character(text: &str) -> Key {
    Key::Character(text.into())
}
