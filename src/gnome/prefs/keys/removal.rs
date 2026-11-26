use trame::display::Platform;
use trame::input::Keymap;
use trame::preferences::Preferences;

pub(super) fn without(
    p: &Preferences,
    platform: Platform,
    action: usize,
    index: usize,
) -> Preferences {
    let mut keys = Keymap::new(platform, &p.shortcuts).keys(action);
    if index < keys.len() {
        keys.remove(index);
    }
    p.with(|n| n.shortcuts = n.shortcuts.with_keys(action, keys, platform))
}
