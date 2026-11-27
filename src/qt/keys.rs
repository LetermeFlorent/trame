use trame::input::{KeyInput, encode};
use trame::term::Modes;
use winit::keyboard::{Key, ModifiersState, NamedKey, SmolStr};

const SHIFT: i32 = 0x0200_0000;
const CONTROL: i32 = 0x0400_0000;
const ALT: i32 = 0x0800_0000;
const META: i32 = 0x1000_0000;
const FUNCTION_FIRST: i32 = 0x0100_0030;
const FUNCTIONS: [NamedKey; 12] = [
    NamedKey::F1,
    NamedKey::F2,
    NamedKey::F3,
    NamedKey::F4,
    NamedKey::F5,
    NamedKey::F6,
    NamedKey::F7,
    NamedKey::F8,
    NamedKey::F9,
    NamedKey::F10,
    NamedKey::F11,
    NamedKey::F12,
];

pub fn encode_qt(key: i32, text: &str, modifiers: i32, modes: Modes) -> Option<Vec<u8>> {
    let state = modifier_state(modifiers);
    let typed = text.chars().next().is_some_and(|c| !c.is_control());
    let (logical, base) = match named(key) {
        Some(named) => (Key::Named(named), Key::Named(named)),
        None => {
            let ch = u32::try_from(key).ok().and_then(char::from_u32)?;
            let base = Key::Character(SmolStr::new(ch.to_lowercase().to_string()));
            let logical = if typed {
                Key::Character(SmolStr::new(text))
            } else {
                base.clone()
            };
            (logical, base)
        }
    };
    encode(
        KeyInput {
            key: &logical,
            base: &base,
            text: typed.then_some(text),
            modifiers: state,
        },
        modes,
    )
}

fn named(key: i32) -> Option<NamedKey> {
    let named = match key {
        0x0100_0000 => NamedKey::Escape,
        0x0100_0001 | 0x0100_0002 => NamedKey::Tab,
        0x0100_0003 => NamedKey::Backspace,
        0x0100_0004 | 0x0100_0005 => NamedKey::Enter,
        0x0100_0006 => NamedKey::Insert,
        0x0100_0007 => NamedKey::Delete,
        0x0100_0010 => NamedKey::Home,
        0x0100_0011 => NamedKey::End,
        0x0100_0012 => NamedKey::ArrowLeft,
        0x0100_0013 => NamedKey::ArrowUp,
        0x0100_0014 => NamedKey::ArrowRight,
        0x0100_0015 => NamedKey::ArrowDown,
        0x0100_0016 => NamedKey::PageUp,
        0x0100_0017 => NamedKey::PageDown,
        0x20 => NamedKey::Space,
        _ => {
            let index = usize::try_from(key - FUNCTION_FIRST).ok()?;
            return FUNCTIONS.get(index).copied();
        }
    };
    Some(named)
}

fn modifier_state(modifiers: i32) -> ModifiersState {
    let pairs = [
        (SHIFT, ModifiersState::SHIFT),
        (CONTROL, ModifiersState::CONTROL),
        (ALT, ModifiersState::ALT),
        (META, ModifiersState::SUPER),
    ];
    pairs
        .into_iter()
        .filter(|(bit, _)| modifiers & bit != 0)
        .fold(ModifiersState::empty(), |all, (_, one)| all | one)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_and_enter_reach_the_shell() {
        assert_eq!(encode_qt(0x41, "a", 0, Modes::default()), Some(b"a".to_vec()));
        assert_eq!(
            encode_qt(0x0100_0004, "\r", 0, Modes::default()),
            Some(b"\r".to_vec())
        );
    }

    #[test]
    fn control_letter_is_a_control_byte() {
        assert_eq!(
            encode_qt(0x43, "\u{3}", CONTROL, Modes::default()),
            Some(vec![3])
        );
    }

    #[test]
    fn arrows_use_escape_sequences() {
        let bytes = encode_qt(0x0100_0013, "", 0, Modes::default()).unwrap();
        assert_eq!(bytes.first(), Some(&0x1b));
    }
}
