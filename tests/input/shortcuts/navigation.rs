use trame::input::{Command, ShortcutInput, shortcut};
use trame::ui::Platform;
use trame::workspace::Edge;
use winit::keyboard::{KeyCode, ModifiersState, NamedKey, PhysicalKey};

use super::{ALT, CONTROL, LOGO, SHIFT, named, press};
use crate::character;

#[test]
fn splits_right_and_down() {
    let right = press(
        Platform::Windows,
        CONTROL | SHIFT,
        character("d"),
        KeyCode::KeyD,
    );
    assert_eq!(right, Some(Command::SplitRight));
    let down = press(
        Platform::Windows,
        CONTROL | SHIFT | ALT,
        character("d"),
        KeyCode::KeyD,
    );
    assert_eq!(down, Some(Command::SplitDown));
    let mac_down = press(Platform::Mac, LOGO | SHIFT, character("d"), KeyCode::KeyD);
    assert_eq!(mac_down, Some(Command::SplitDown));
}

#[test]
fn reads_a_digit_by_its_physical_key_whatever_the_layout_prints() {
    let azerty = press(Platform::Windows, CONTROL, character("à"), KeyCode::Digit0);
    assert_eq!(azerty, Some(Command::FontReset));
    let mac = press(Platform::Mac, LOGO, character("0"), KeyCode::Digit0);
    assert_eq!(mac, Some(Command::FontReset));
}

#[test]
fn alt_and_a_digit_reach_the_shell() {
    let alt_one = press(Platform::Windows, ALT, character("&"), KeyCode::Digit1);
    assert_eq!(alt_one, None);
}

#[test]
fn changes_the_font_size() {
    let bigger = press(Platform::Windows, CONTROL, character("="), KeyCode::Equal);
    assert_eq!(bigger, Some(Command::FontBigger));
    let plus = press(
        Platform::Linux,
        CONTROL | SHIFT,
        character("+"),
        KeyCode::Equal,
    );
    assert_eq!(plus, Some(Command::FontBigger));
    let azerty_minus = press(Platform::Windows, CONTROL, character("-"), KeyCode::Digit6);
    assert_eq!(azerty_minus, Some(Command::FontSmaller));
    let numpad = press(
        Platform::Windows,
        CONTROL,
        character("+"),
        KeyCode::NumpadAdd,
    );
    assert_eq!(numpad, Some(Command::FontBigger));
    let azerty_reset = press(Platform::Windows, CONTROL, character("à"), KeyCode::Digit0);
    assert_eq!(azerty_reset, Some(Command::FontReset));
    let mac_reset = press(Platform::Mac, LOGO, character("0"), KeyCode::Digit0);
    assert_eq!(mac_reset, Some(Command::FontReset));
}

#[test]
fn reads_the_font_keys_when_the_position_is_unknown() {
    let unknown = PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::Unidentified);
    let plus = ShortcutInput {
        key: &character("+"),
        base: &character("="),
        physical: unknown,
        modifiers: CONTROL,
    };
    let bigger = shortcut(plus, Platform::Windows);
    assert_eq!(bigger, Some(Command::FontBigger));
}

#[test]
fn moves_focus_between_panes() {
    let left = named(Platform::Windows, CONTROL | ALT, NamedKey::ArrowLeft);
    assert_eq!(left, Some(Command::FocusPane(Edge::Left)));
    let right = named(Platform::Mac, LOGO | ALT, NamedKey::ArrowRight);
    assert_eq!(right, Some(Command::FocusPane(Edge::Right)));
    let down = named(Platform::Linux, CONTROL | ALT, NamedKey::ArrowDown);
    assert_eq!(down, Some(Command::FocusPane(Edge::Bottom)));
    assert_eq!(named(Platform::Windows, ALT, NamedKey::ArrowUp), None);
}

#[test]
fn cycles_tabs_and_instances() {
    let windows = Platform::Windows;
    assert_eq!(
        named(windows, CONTROL, NamedKey::Tab),
        Some(Command::NextTab)
    );
    assert_eq!(
        named(windows, CONTROL | SHIFT, NamedKey::Tab),
        Some(Command::PreviousTab)
    );
    assert_eq!(
        named(windows, CONTROL, NamedKey::PageDown),
        Some(Command::NextTab)
    );
    let previous = named(windows, CONTROL | SHIFT, NamedKey::PageUp);
    assert_eq!(previous, Some(Command::PreviousInstance));
}

#[test]
fn finds_with_shift_and_leaves_the_plain_control_key_to_the_shell() {
    let find = |platform, modifiers| press(platform, modifiers, character("f"), KeyCode::KeyF);
    for platform in [Platform::Windows, Platform::Linux] {
        assert_eq!(find(platform, CONTROL | SHIFT), Some(Command::Find));
        assert_eq!(find(platform, CONTROL), None);
    }
    assert_eq!(find(Platform::Mac, LOGO), Some(Command::Find));
}

#[test]
fn scrolls_and_pastes_from_the_keyboard() {
    let windows = Platform::Windows;
    assert_eq!(
        named(windows, SHIFT, NamedKey::PageUp),
        Some(Command::ScrollPageUp)
    );
    assert_eq!(
        named(windows, CONTROL | SHIFT, NamedKey::Home),
        Some(Command::ScrollTop)
    );
    assert_eq!(
        named(windows, CONTROL | SHIFT, NamedKey::End),
        Some(Command::ScrollBottom)
    );
    assert_eq!(
        named(windows, SHIFT, NamedKey::Insert),
        Some(Command::Paste)
    );
    assert_eq!(named(windows, SHIFT, NamedKey::Home), None);
    assert_eq!(
        named(windows, ModifiersState::empty(), NamedKey::PageUp),
        None
    );
}
