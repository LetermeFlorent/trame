use trame::geometry::Point;
use trame::input::{
    MouseAction, MouseButton, MouseEvent, MouseModifiers, WheelAction, arrow_keys, encode_mouse,
    wheel_action,
};
use trame::session::SessionId;
use trame::term::{Modes, Screen};
use trame::ui::Motion;
use winit::keyboard::ModifiersState;

use crate::gnome::state::WindowState;

const WHEEL_LINES: f32 = 3.0;
const MAX_WHEEL_REPORTS: usize = 10;

pub fn scroll_lines(
    state: &mut WindowState,
    dy: f32,
    pixel: bool,
    (id, point): (SessionId, Point),
) {
    if state.picture_open {
        return;
    }
    let step = if pixel {
        -dy / state.cell_size.1.max(1.0)
    } else {
        -dy * WHEEL_LINES
    };
    state.wheel += step;
    let whole = state.wheel.trunc();
    state.wheel -= whole;
    if whole == 0.0 {
        return;
    }
    scroll_session(state, id, whole as isize, point);
}

fn scroll_session(state: &mut WindowState, id: SessionId, lines: isize, point: Point) {
    let Some(session) = state.desk.sessions.get(id) else {
        return;
    };
    let mut terminal = session.terminal();
    let modes = terminal.screen().modes();
    match wheel_action(lines, modes) {
        WheelAction::History(n) => {
            scroll_history(
                &mut state.motion,
                id,
                terminal.screen_mut(),
                n,
                state.desk.preferences.smooth_scroll,
            );
            drop(terminal);
        }
        WheelAction::Keys(count, up) => {
            drop(terminal);
            session.write(arrow_keys(count, up, modes));
        }
        WheelAction::Report => {
            let grid = (terminal.screen().rows(), terminal.screen().cols());
            drop(terminal);
            if let Some(cell) = clamped_cell((point.x, point.y), state.cell_size, grid) {
                session.write(wheel_packets(state, lines, cell, modes));
            }
        }
        WheelAction::Ignore => {}
    }
}

pub fn clamped_cell(
    point: (f32, f32),
    cell_size: (f32, f32),
    (rows, cols): (usize, usize),
) -> Option<(usize, usize)> {
    if cell_size.0 <= 0.0 || cell_size.1 <= 0.0 || rows == 0 || cols == 0 {
        return None;
    }
    let index = |at: f32, size: f32| (at / size).floor().max(0.0) as usize;
    Some((
        index(point.1, cell_size.1).min(rows - 1),
        index(point.0, cell_size.0).min(cols - 1),
    ))
}

pub(super) fn wheel_packets(
    state: &WindowState,
    lines: isize,
    (row, col): (usize, usize),
    modes: Modes,
) -> Vec<u8> {
    let event = MouseEvent {
        action: MouseAction::Press,
        button: Some(if lines > 0 {
            MouseButton::WheelUp
        } else {
            MouseButton::WheelDown
        }),
        col,
        row,
        modifiers: mouse_mods(state.modifiers),
    };
    encode_mouse(&event, modes)
        .unwrap_or_default()
        .repeat(lines.unsigned_abs().min(MAX_WHEEL_REPORTS))
}

fn mouse_mods(m: ModifiersState) -> MouseModifiers {
    MouseModifiers {
        shift: m.shift_key(),
        alt: m.alt_key(),
        ctrl: m.control_key(),
    }
}

pub fn scroll_history(
    motion: &mut Motion,
    id: SessionId,
    screen: &mut Screen,
    lines: isize,
    smooth: bool,
) {
    motion.tick(std::time::Instant::now());
    let before = screen.grid().display_offset();
    screen.scroll_display(lines);
    let after = screen.grid().display_offset();
    match smooth {
        true => motion.scroll_by(id, before as f32 - after as f32, screen.rows() as f32),
        false => motion.stop_scroll(id),
    }
}
