use trame::geometry::Point;
use trame::session::SessionId;
use trame::term::{Modes, Terminal};
use trame::ui::Motion;

use crate::gnome::actions::tests::test_state;
use crate::gnome::input::scroll::{clamped_cell, scroll_history, scroll_lines, wheel_packets};

#[test]
fn scroll_history_moves_the_display_and_wheel_keeps_fractions() {
    let mut term = Terminal::new(4, 20, 100);
    term.feed("line\r\n".repeat(20).as_bytes());
    let mut motion = Motion::default();
    scroll_history(&mut motion, SessionId(1), term.screen_mut(), 2, false);
    assert_eq!(term.screen().grid().display_offset(), 2);
    let mut state = test_state();
    let at = (SessionId(1), Point { x: 0.0, y: 0.0 });
    scroll_lines(&mut state, -0.1, false, at);
    assert!((state.wheel - 0.3).abs() < f32::EPSILON);
    state.picture_open = true;
    scroll_lines(&mut state, -0.1, false, at);
    assert!((state.wheel - 0.3).abs() < f32::EPSILON);
}

#[test]
fn wheel_cells_clamp_to_the_grid_from_logical_points() {
    let cell = (10.0, 20.0);
    assert_eq!(clamped_cell((25.0, 41.0), cell, (24, 80)), Some((2, 2)));
    assert_eq!(clamped_cell((-6.0, -7.0), cell, (24, 80)), Some((0, 0)));
    assert_eq!(
        clamped_cell((5000.0, 900.0), cell, (24, 80)),
        Some((23, 79))
    );
    assert_eq!(clamped_cell((5.0, 5.0), cell, (0, 80)), None);
    let state = test_state();
    let mut sgr = Modes::MOUSE_CLICK;
    sgr.insert(Modes::MOUSE_SGR);
    assert_eq!(
        wheel_packets(&state, 2, (3, 7), sgr),
        b"\x1b[<64;8;4M".repeat(2)
    );
}
