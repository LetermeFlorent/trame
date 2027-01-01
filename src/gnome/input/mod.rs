pub mod clipboard;
pub mod file_drop;
mod keycodes;
pub use keycodes::accel_of;
pub mod keys;
pub mod scroll;
#[cfg(test)]
mod tests;

use gtk::gdk;
use trame::input::Command;

use crate::gnome::state::WindowState;
use keys::{DecodedKey, gdk_modifiers, takes_key};
use scroll::scroll_history;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureOutcome {
    Pass,
    Consumed,
    Copy,
    Paste,
    Find,
    ClosePicture,
}

pub fn handle_capture_key(
    state: &mut WindowState,
    exiting: bool,
    decoded: &DecodedKey,
) -> CaptureOutcome {
    if let Some(modal) = modal_capture(state, decoded) {
        return modal;
    }
    state.modifiers = decoded.modifiers;
    let cmd = state
        .keymap()
        .command_for(decoded.shortcut_input())
        .filter(|c| claims(state, *c));
    match cmd {
        None => CaptureOutcome::Pass,
        Some(cmd) => run_shortcut(state, exiting, cmd),
    }
}

fn modal_capture(state: &mut WindowState, decoded: &DecodedKey) -> Option<CaptureOutcome> {
    if state.desk.closing.is_some() {
        return Some(CaptureOutcome::Pass);
    }
    if state.picture_open {
        let out = if decoded.is_escape() {
            CaptureOutcome::ClosePicture
        } else {
            CaptureOutcome::Consumed
        };
        return Some(out);
    }
    None
}

pub fn run_shortcut(state: &mut WindowState, exiting: bool, cmd: Command) -> CaptureOutcome {
    match cmd {
        Command::Copy => CaptureOutcome::Copy,
        Command::Paste => CaptureOutcome::Paste,
        Command::Find => CaptureOutcome::Find,
        Command::ScrollPageUp => scroll_active(state, Scroll::Pages(1)),
        Command::ScrollPageDown => scroll_active(state, Scroll::Pages(-1)),
        Command::ScrollTop => scroll_active(state, Scroll::Top),
        Command::ScrollBottom => scroll_active(state, Scroll::Bottom),
        other => {
            state.run_command(exiting, other);
            CaptureOutcome::Consumed
        }
    }
}

fn claims(state: &WindowState, command: Command) -> bool {
    state
        .desk
        .sessions
        .active(&state.desk.workspace)
        .is_none_or(|s| takes_key(command, state.modifiers, &s.terminal()))
}

enum Scroll {
    Pages(isize),
    Top,
    Bottom,
}

fn scroll_active(state: &mut WindowState, scroll: Scroll) -> CaptureOutcome {
    let Some(session) = state.desk.sessions.active(&state.desk.workspace) else {
        return CaptureOutcome::Consumed;
    };
    let id = session.id();
    let mut terminal = session.terminal();
    let screen = terminal.screen_mut();
    match scroll {
        Scroll::Top => {
            screen.scroll_display(screen.grid().history_len() as isize);
            state.motion.stop_scroll(id);
        }
        Scroll::Bottom => {
            screen.reset_display();
            state.motion.stop_scroll(id);
        }
        Scroll::Pages(pages) => {
            let page = screen.rows().saturating_sub(1).max(1) as isize;
            let smooth = state.desk.preferences.smooth_scroll;
            scroll_history(&mut state.motion, id, screen, pages * page, smooth);
        }
    }
    CaptureOutcome::Consumed
}

pub fn update_modifiers(state: &mut WindowState, mask: gdk::ModifierType) {
    state.modifiers = gdk_modifiers(mask);
}
