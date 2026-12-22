use winit::keyboard::{Key, ModifiersState, NamedKey};

use trame::ui::Platform;
use trame::workspace::Move;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act<'a> {
    Go(Move),
    Extend(Move),
    Erase(Move),
    Insert(&'a str),
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    Save,
}

pub(super) fn act<'a>(
    key: &Key,
    text: Option<&'a str>,
    held: ModifiersState,
    platform: Platform,
) -> Option<Act<'a>> {
    let mac = platform == Platform::Mac;
    let (command, by_word) = match mac {
        true => (held.super_key(), held.alt_key()),
        false => (held.control_key(), held.control_key()),
    };
    let third_level = match platform {
        Platform::Mac => held.alt_key() && !held.control_key(),
        Platform::Windows => held.alt_key() && held.control_key(),
        _ => false,
    };
    let combined = held.control_key() || held.alt_key() || held.super_key();
    if let Key::Named(named) = key
        && let Some(act) = named_act(*named, held.shift_key(), by_word)
    {
        return Some(act);
    }
    if command && !third_level && !(held.alt_key() && !mac) {
        return letter_act(key, held.shift_key());
    }
    text.filter(|_| !combined || (third_level && !held.super_key()))
        .filter(|text| !text.is_empty() && !text.chars().any(char::is_control))
        .map(Act::Insert)
}

fn named_act(named: NamedKey, shift: bool, by_word: bool) -> Option<Act<'static>> {
    let either = |plain, whole| if by_word { whole } else { plain };
    let step = match named {
        NamedKey::Enter => return Some(Act::Insert("\n")),
        NamedKey::Tab => return Some(Act::Insert("\t")),
        NamedKey::Backspace => return Some(Act::Erase(either(Move::Left, Move::WordLeft))),
        NamedKey::Delete => return Some(Act::Erase(either(Move::Right, Move::WordRight))),
        NamedKey::ArrowLeft => either(Move::Left, Move::WordLeft),
        NamedKey::ArrowRight => either(Move::Right, Move::WordRight),
        NamedKey::ArrowUp => Move::Up,
        NamedKey::ArrowDown => Move::Down,
        NamedKey::Home => either(Move::Home, Move::Top),
        NamedKey::End => either(Move::End, Move::Bottom),
        NamedKey::PageUp => Move::PageUp,
        NamedKey::PageDown => Move::PageDown,
        _ => return None,
    };
    Some(if shift {
        Act::Extend(step)
    } else {
        Act::Go(step)
    })
}

fn letter_act(key: &Key, shift: bool) -> Option<Act<'static>> {
    let Key::Character(letter) = key else {
        return None;
    };
    match (letter.to_lowercase().as_str(), shift) {
        ("a", false) => Some(Act::SelectAll),
        ("c", _) => Some(Act::Copy),
        ("x", false) => Some(Act::Cut),
        ("v", _) => Some(Act::Paste),
        ("z", false) => Some(Act::Undo),
        ("z", true) | ("y", false) => Some(Act::Redo),
        ("s", false) => Some(Act::Save),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: ModifiersState = ModifiersState::empty();
    const CONTROL: ModifiersState = ModifiersState::CONTROL;
    const ALT: ModifiersState = ModifiersState::ALT;
    const SHIFT: ModifiersState = ModifiersState::SHIFT;
    const SUPER: ModifiersState = ModifiersState::SUPER;

    fn letter(text: &str, held: ModifiersState, platform: Platform) -> Option<Act<'_>> {
        act(&Key::Character(text.into()), Some(text), held, platform)
    }

    fn named(key: NamedKey, held: ModifiersState) -> Option<Act<'static>> {
        act(&Key::Named(key), None, held, Platform::Linux)
    }

    #[test]
    fn combined_letters_are_never_typed() {
        for held in [CONTROL, ALT, SUPER, CONTROL | ALT, CONTROL | SHIFT] {
            for text in ["a", "b", "c", "é", "1", "@", "V", " "] {
                let found = letter(text, held, Platform::Linux);
                assert!(!matches!(found, Some(Act::Insert(_))), "{text} {held:?}");
            }
        }
        assert_eq!(letter("a", CONTROL, Platform::Linux), Some(Act::SelectAll));
        assert_eq!(letter("x", CONTROL, Platform::Linux), Some(Act::Cut));
        assert_eq!(
            letter("Z", CONTROL | SHIFT, Platform::Linux),
            Some(Act::Redo)
        );
        assert_eq!(letter("c", SUPER, Platform::Mac), Some(Act::Copy));
        assert_eq!(letter("a", CONTROL, Platform::Mac), None);
    }

    #[test]
    fn plain_shifted_and_third_level_text_is_typed() {
        assert_eq!(letter("a", NONE, Platform::Linux), Some(Act::Insert("a")));
        assert_eq!(letter("A", SHIFT, Platform::Linux), Some(Act::Insert("A")));
        assert_eq!(letter("@", NONE, Platform::Linux), Some(Act::Insert("@")));
        assert_eq!(
            letter("@", CONTROL | ALT, Platform::Windows),
            Some(Act::Insert("@"))
        );
        assert_eq!(letter("@", ALT, Platform::Mac), Some(Act::Insert("@")));
        assert_eq!(letter("\u{1b}", NONE, Platform::Linux), None);
        assert_eq!(letter("", NONE, Platform::Linux), None);
    }

    #[test]
    fn arrows_move_extend_and_jump_by_word() {
        assert_eq!(named(NamedKey::ArrowLeft, NONE), Some(Act::Go(Move::Left)));
        assert_eq!(
            named(NamedKey::ArrowLeft, CONTROL | SHIFT),
            Some(Act::Extend(Move::WordLeft))
        );
        assert_eq!(
            named(NamedKey::Backspace, CONTROL),
            Some(Act::Erase(Move::WordLeft))
        );
        assert_eq!(named(NamedKey::End, CONTROL), Some(Act::Go(Move::Bottom)));
        assert_eq!(named(NamedKey::F5, NONE), None);
        let space = act(
            &Key::Named(NamedKey::Space),
            Some(" "),
            NONE,
            Platform::Linux,
        );
        assert_eq!(space, Some(Act::Insert(" ")));
    }
}
