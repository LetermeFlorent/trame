use trame::input::{Combo, Overrides, Pressed, ShortcutInput, pressed};
use trame::ui::frame::KeyNotice;

use crate::gnome::state::WindowState;

impl WindowState {
    pub fn capture_shortcut(&mut self, input: ShortcutInput, is_esc: bool) {
        if is_esc && self.modifiers.is_empty() {
            return self.stop_capture(None);
        }
        let combo = match pressed(input, self.metrics.platform) {
            Pressed::Modifier => return,
            Pressed::Typing => return self.stop_capture(Some(KeyNotice::Typing)),
            Pressed::Unsupported => return self.stop_capture(Some(KeyNotice::Unsupported)),
            Pressed::Combo(c) => c,
        };
        let Some(action) = self.keys.and_then(|k| k.action) else {
            return;
        };
        let owner = self
            .keymap()
            .owner(&combo)
            .or_else(|| self.keymap().action_for(input));
        self.assign_combo(action, combo, owner);
    }

    fn assign_combo(&mut self, action: usize, combo: Combo, owner: Option<usize>) {
        match owner {
            Some(o) if o != action => self.stop_capture(Some(KeyNotice::Taken(o))),
            Some(_) => self.stop_capture(None),
            None => {
                let platform = self.metrics.platform;
                let mut keys: Vec<Combo> = self.keymap().keys(action);
                keys.push(combo);
                let next = self
                    .desk
                    .preferences
                    .shortcuts
                    .with_keys(action, keys, platform);
                self.set_shortcuts(next);
                self.stop_capture(None);
            }
        }
    }

    fn stop_capture(&mut self, notice: Option<KeyNotice>) {
        if let Some(k) = self.keys.as_mut() {
            if notice.is_none() {
                k.capturing = false;
            }
            k.notice = notice;
        }
        self.relayout();
    }

    pub fn set_shortcuts(&mut self, shortcuts: Overrides) {
        let next = self.desk.preferences.with(|n| n.shortcuts = shortcuts);
        self.set_preferences(next);
    }
}
