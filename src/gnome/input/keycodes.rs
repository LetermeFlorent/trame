use std::ops::RangeInclusive;

use gtk::gdk;
use gtk::prelude::ToValue;
use trame::input::{Combo, Trigger};
use winit::keyboard::{KeyCode, NamedKey, NativeKeyCode, PhysicalKey};

const FIRST_EVDEV_DIGIT: u32 = 10;
const LAST_EVDEV_DIGIT: u32 = 19;
const UNICODE_KEYVAL: u32 = 0x0100_0000;
const DECIMAL: u32 = 10;
const PRINTABLE_ASCII: RangeInclusive<u32> = 0x20..=0x7e;
const PRINTABLE_LATIN1: RangeInclusive<u32> = 0xa0..=0xff;
const NUMPAD: [(gdk::Key, KeyCode); 15] = [
    (gdk::Key::KP_0, KeyCode::Numpad0),
    (gdk::Key::KP_1, KeyCode::Numpad1),
    (gdk::Key::KP_2, KeyCode::Numpad2),
    (gdk::Key::KP_3, KeyCode::Numpad3),
    (gdk::Key::KP_4, KeyCode::Numpad4),
    (gdk::Key::KP_5, KeyCode::Numpad5),
    (gdk::Key::KP_6, KeyCode::Numpad6),
    (gdk::Key::KP_7, KeyCode::Numpad7),
    (gdk::Key::KP_8, KeyCode::Numpad8),
    (gdk::Key::KP_9, KeyCode::Numpad9),
    (gdk::Key::KP_Add, KeyCode::NumpadAdd),
    (gdk::Key::KP_Subtract, KeyCode::NumpadSubtract),
    (gdk::Key::KP_Multiply, KeyCode::NumpadMultiply),
    (gdk::Key::KP_Divide, KeyCode::NumpadDivide),
    (gdk::Key::KP_Decimal, KeyCode::NumpadDecimal),
];

pub fn named_key(keyval: gdk::Key) -> Option<NamedKey> {
    Some(match keyval {
        gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::ISO_Enter => NamedKey::Enter,
        gdk::Key::Tab | gdk::Key::ISO_Left_Tab | gdk::Key::KP_Tab => NamedKey::Tab,
        gdk::Key::BackSpace => NamedKey::Backspace,
        gdk::Key::Escape => NamedKey::Escape,
        gdk::Key::space | gdk::Key::KP_Space => NamedKey::Space,
        gdk::Key::Insert | gdk::Key::KP_Insert => NamedKey::Insert,
        gdk::Key::Delete | gdk::Key::KP_Delete => NamedKey::Delete,
        gdk::Key::Up | gdk::Key::KP_Up => NamedKey::ArrowUp,
        gdk::Key::Down | gdk::Key::KP_Down => NamedKey::ArrowDown,
        gdk::Key::Left | gdk::Key::KP_Left => NamedKey::ArrowLeft,
        gdk::Key::Right | gdk::Key::KP_Right => NamedKey::ArrowRight,
        gdk::Key::Home | gdk::Key::KP_Home => NamedKey::Home,
        gdk::Key::End | gdk::Key::KP_End => NamedKey::End,
        gdk::Key::Page_Up | gdk::Key::KP_Page_Up => NamedKey::PageUp,
        gdk::Key::Page_Down | gdk::Key::KP_Page_Down => NamedKey::PageDown,
        _ => return extra_named(keyval),
    })
}

fn extra_named(keyval: gdk::Key) -> Option<NamedKey> {
    const EXTRA: [(gdk::Key, NamedKey); 22] = [
        (gdk::Key::F1, NamedKey::F1),
        (gdk::Key::F2, NamedKey::F2),
        (gdk::Key::F3, NamedKey::F3),
        (gdk::Key::F4, NamedKey::F4),
        (gdk::Key::F5, NamedKey::F5),
        (gdk::Key::F6, NamedKey::F6),
        (gdk::Key::F7, NamedKey::F7),
        (gdk::Key::F8, NamedKey::F8),
        (gdk::Key::F9, NamedKey::F9),
        (gdk::Key::F10, NamedKey::F10),
        (gdk::Key::F11, NamedKey::F11),
        (gdk::Key::F12, NamedKey::F12),
        (gdk::Key::Shift_L, NamedKey::Shift),
        (gdk::Key::Shift_R, NamedKey::Shift),
        (gdk::Key::Control_L, NamedKey::Control),
        (gdk::Key::Control_R, NamedKey::Control),
        (gdk::Key::Alt_L, NamedKey::Alt),
        (gdk::Key::Alt_R, NamedKey::Alt),
        (gdk::Key::ISO_Level3_Shift, NamedKey::AltGraph),
        (gdk::Key::Super_L, NamedKey::Super),
        (gdk::Key::Super_R, NamedKey::Super),
        (gdk::Key::Caps_Lock, NamedKey::CapsLock),
    ];
    EXTRA.iter().find(|(k, _)| *k == keyval).map(|(_, n)| *n)
}

pub fn physical_of(keyval: gdk::Key, keycode: u32) -> PhysicalKey {
    const DIGITS: [KeyCode; 10] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Digit0,
    ];
    if (FIRST_EVDEV_DIGIT..=LAST_EVDEV_DIGIT).contains(&keycode) {
        return PhysicalKey::Code(DIGITS[(keycode - FIRST_EVDEV_DIGIT) as usize]);
    }
    NUMPAD.iter().find(|(k, _)| *k == keyval).map_or(
        PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
        |(_, c)| PhysicalKey::Code(*c),
    )
}

pub fn accel_of(combo: &Combo) -> Option<(gdk::Key, gdk::ModifierType)> {
    let key = match combo.trigger {
        Trigger::Char(single) => keyval(single)?,
        Trigger::Digit(digit) => keyval(char::from_digit(u32::from(digit), DECIMAL)?)?,
        Trigger::Numpad(code) => NUMPAD.iter().find(|(_, c)| *c == code)?.0,
        Trigger::Named(_) => gdk::Key::from_name(gdk_name(&combo.trigger.text()))?,
    };
    let bits = [
        gdk::ModifierType::CONTROL_MASK,
        gdk::ModifierType::SHIFT_MASK,
        gdk::ModifierType::ALT_MASK,
        gdk::ModifierType::SUPER_MASK,
    ];
    let mods = bits
        .into_iter()
        .zip(combo.chord.flags())
        .filter(|(_, on)| *on)
        .fold(gdk::ModifierType::empty(), |all, (bit, _)| all | bit);
    Some((key, mods))
}

fn keyval(single: char) -> Option<gdk::Key> {
    let code = u32::from(single);
    let latin = PRINTABLE_ASCII.contains(&code) || PRINTABLE_LATIN1.contains(&code);
    let raw = if latin { code } else { UNICODE_KEYVAL | code };
    raw.to_value().get().ok()
}

fn gdk_name(text: &str) -> &str {
    match text {
        "Enter" => "Return",
        "Space" => "space",
        "Backspace" => "BackSpace",
        "PageUp" => "Page_Up",
        "PageDown" => "Page_Down",
        other => other,
    }
}
