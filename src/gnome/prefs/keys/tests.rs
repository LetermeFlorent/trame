use trame::display::Platform;
use trame::input::{Keymap, Overrides};
use trame::locale::Language;
use trame::ui::frame::{KeyNotice, key_label};

use super::capture::notice_text;
use super::removal::without;
use super::{KeyLabels, keys_text};
use crate::gnome::actions::tests::test_state;

#[test]
fn keys_text_lists_combos_or_says_none() {
    let strings = Language::English.strings();
    let keymap = Keymap::new(Platform::Linux, &Overrides::default());
    let keys = keymap.keys(0);
    let first = key_label(&keys[0], strings.keys, Platform::Linux);
    assert!(
        keys_text(
            &keys,
            KeyLabels {
                strings,
                platform: Platform::Linux
            }
        )
        .starts_with(&first)
    );
    assert_eq!(
        keys_text(
            &[],
            KeyLabels {
                strings,
                platform: Platform::Linux
            }
        ),
        strings.keys.no_key
    );
}

#[test]
fn notice_text_names_the_owner_of_a_taken_key() {
    let strings = Language::English.strings();
    let taken = notice_text(strings, KeyNotice::Taken(0));
    assert!(taken.contains(strings.keys.actions[0]));
    assert_eq!(notice_text(strings, KeyNotice::Typing), strings.keys.typing);
}

#[test]
fn without_removes_one_key_and_ignores_a_missing_index() {
    let prefs = test_state().desk.preferences;
    let before = Keymap::new(Platform::Linux, &prefs.shortcuts).keys(0);
    let removed = without(&prefs, Platform::Linux, 0, 0);
    let after = Keymap::new(Platform::Linux, &removed.shortcuts).keys(0);
    assert_eq!(after.len(), before.len() - 1);
    let kept = without(&prefs, Platform::Linux, 0, before.len());
    assert_eq!(kept.shortcuts, prefs.shortcuts);
}
