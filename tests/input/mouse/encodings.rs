use trame::input::{MouseButton, encode_mouse};
use trame::term::{Modes, Terminal};

use super::{legacy, motion, press, release, sgr_click};
use crate::modes;

#[test]
fn click_mode_ignores_motion() {
    let dragged = motion(Some(MouseButton::Left), 1, 1);
    assert_eq!(encode_mouse(&dragged, sgr_click()), None);
    assert_eq!(encode_mouse(&motion(None, 1, 1), sgr_click()), None);
}

#[test]
fn drag_mode_reports_motion_only_with_a_button() {
    let drag = modes(&[Modes::MOUSE_DRAG, Modes::MOUSE_SGR]);
    let found = encode_mouse(&motion(Some(MouseButton::Left), 1, 2), drag);
    assert_eq!(found.as_deref(), Some(&b"\x1b[<32;2;3M"[..]));
    assert_eq!(encode_mouse(&motion(None, 1, 2), drag), None);
}

#[test]
fn motion_mode_reports_hover_as_button_three() {
    let all = modes(&[Modes::MOUSE_MOTION, Modes::MOUSE_SGR]);
    let found = encode_mouse(&motion(None, 1, 2), all);
    assert_eq!(found.as_deref(), Some(&b"\x1b[<35;2;3M"[..]));
    let found = encode_mouse(&motion(Some(MouseButton::Right), 1, 2), all);
    assert_eq!(found.as_deref(), Some(&b"\x1b[<34;2;3M"[..]));
    let found = encode_mouse(&motion(None, 0, 0), modes(&[Modes::MOUSE_MOTION]));
    assert_eq!(found, legacy(67, 33, 33));
}

#[test]
fn urxvt_mode_sends_decimal_codes_with_legacy_release() {
    let urxvt = modes(&[Modes::MOUSE_CLICK, Modes::MOUSE_URXVT]);
    let found = encode_mouse(&press(MouseButton::Left, 4, 9), urxvt);
    assert_eq!(found.as_deref(), Some(&b"\x1b[32;5;10M"[..]));
    let found = encode_mouse(&release(MouseButton::Right, 499, 299), urxvt);
    assert_eq!(found.as_deref(), Some(&b"\x1b[35;500;300M"[..]));
}

#[test]
fn utf8_mode_widens_coordinates_past_223() {
    let utf8 = modes(&[Modes::MOUSE_CLICK, Modes::MOUSE_UTF8]);
    let found = encode_mouse(&press(MouseButton::Left, 0, 0), utf8);
    assert_eq!(found, legacy(32, 33, 33));
    let found = encode_mouse(&press(MouseButton::Left, 200, 5000), utf8);
    assert_eq!(found, Some(b"\x1b[M \xc3\xa9\xdf\xbf".to_vec()));
}

#[test]
fn sgr_wins_over_urxvt_and_utf8() {
    let all = modes(&[
        Modes::MOUSE_CLICK,
        Modes::MOUSE_SGR,
        Modes::MOUSE_URXVT,
        Modes::MOUSE_UTF8,
    ]);
    let found = encode_mouse(&press(MouseButton::Left, 0, 0), all);
    assert_eq!(found.as_deref(), Some(&b"\x1b[<0;1;1M"[..]));
}

#[test]
fn private_modes_1005_and_1015_toggle_the_encodings() {
    let mut terminal = Terminal::new(4, 20, 0);
    terminal.feed(b"\x1b[?1005h\x1b[?1015h");
    let set = terminal.screen().modes();
    assert!(set.contains(Modes::MOUSE_UTF8) && set.contains(Modes::MOUSE_URXVT));
    terminal.feed(b"\x1b[?1005l\x1b[?1015l");
    let reset = terminal.screen().modes();
    assert!(!reset.intersects(Modes::MOUSE_UTF8) && !reset.intersects(Modes::MOUSE_URXVT));
}
