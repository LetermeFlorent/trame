use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, KeyEvent};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;

use trame::geometry::{Point, Rect};
use trame::input::{Command, KeyInput, Keymap, ShortcutInput, encode};
use trame::term::Modes;
use trame::ui::terminal::{CursorPlace, Preedit};

use super::copy::{after_copy, takes_key};
use crate::app::running::Running;
use crate::app::window;

const FOCUS_IN: &[u8] = b"\x1b[I";
const FOCUS_OUT: &[u8] = b"\x1b[O";

impl Running {
    pub(in crate::app::running) fn key(&mut self, exiting: bool, event: &KeyEvent) {
        if self.frame.blocked
            || self.view.preedit.is_some()
            || event.state != ElementState::Pressed
            || self.closing_key(event)
            || self.picture_key(is_escape(event))
            || self.drag_key(&event.logical_key)
            || self.menu_key(exiting, event)
            || self.editing_key(event)
            || self.settings_key(event)
        {
            return;
        }
        if let Some(command) = self
            .shortcut_for(event)
            .filter(|command| self.claims(*command))
        {
            self.command(exiting, command);
            return;
        }
        let base = event.key_without_modifiers();
        let key_input = KeyInput {
            key: &event.logical_key,
            base: &base,
            text: event.text_with_all_modifiers(),
            modifiers: self.modifiers,
        };
        self.write_to_active(|modes| encode(key_input, modes).unwrap_or_default());
    }

    pub(in crate::app::running) fn ime(&mut self, ime: Ime) {
        self.view.preedit = None;
        match ime {
            Ime::Commit(text) if self.ime.is_some() && !self.frame.blocked => {
                self.write_to_active(|_| text.into_bytes())
            }
            Ime::Preedit(text, cursor) if !text.is_empty() => {
                self.view.preedit = Some(Preedit { text, cursor })
            }
            _ => {}
        }
        self.window.request_redraw();
    }

    pub(in crate::app::running) fn sync_ime(&mut self) {
        let wanted = self.view.window_focused
            && !self.frame.blocked
            && self.desk.closing.is_none()
            && self.picture.is_none()
            && self.menu.is_none()
            && self.editing.is_none()
            && self.setting_field.is_none()
            && self.settings.is_none();
        if !wanted {
            if self.ime.take().is_some() {
                self.window.set_ime_allowed(false);
                self.view.preedit = None;
            }
            return;
        }
        let area = self.ime_area().or(self.ime).unwrap_or_default();
        if self.ime == Some(area) {
            return;
        }
        if self.ime.is_none() {
            self.window.set_ime_allowed(true);
        }
        self.ime = Some(area);
        self.window.set_ime_cursor_area(
            PhysicalPosition::new(area.x, area.y),
            PhysicalSize::new(area.width, area.height),
        );
    }

    fn ime_area(&self) -> Option<Rect> {
        let pane = self.frame.panes.iter().find(|pane| pane.focused)?;
        let id = pane.active?;
        let session = self.desk.sessions.get(id)?;
        let terminal = session.terminal();
        let place = CursorPlace::caret(terminal.screen())?;
        let metrics = self.text.cell_metrics();
        let scroll = (self.motion.scroll_offset(id) * metrics.height).round();
        let origin = Point::new(pane.terminal.x, pane.terminal.y + scroll);
        let cell = place.rect(origin, &metrics);
        let Some(preedit) = &self.view.preedit else {
            return Some(cell);
        };
        let right = origin.x + terminal.screen().grid().cols() as f32 * metrics.width;
        let bounds = (origin.x, right);
        Some(preedit.place(cell, bounds, &metrics).caret.unwrap_or(cell))
    }

    pub(in crate::app::running) fn shortcut_for(&mut self, event: &KeyEvent) -> Option<Command> {
        let base = event.key_without_modifiers();
        let input = shortcut_input(event, &base, self.modifiers);
        self.keymap().command_for(input)
    }

    pub(in crate::app::running) fn keymap(&mut self) -> &Keymap {
        let platform = self.metrics.platform;
        self.keymap
            .get(&self.desk.preferences.shortcuts, |overrides| {
                Keymap::new(platform, overrides)
            })
    }

    fn claims(&self, command: Command) -> bool {
        self.desk
            .sessions
            .active(&self.desk.workspace)
            .is_none_or(|session| takes_key(command, self.modifiers, &session.terminal()))
    }

    pub(in crate::app::running) fn copy_shortcut(&mut self) {
        self.copy_selection();
        if let Some(session) = self.desk.sessions.active(&self.desk.workspace) {
            after_copy(&mut session.terminal(), self.modifiers);
        }
    }

    pub(in crate::app::running) fn write_to_active(
        &mut self,
        bytes_for: impl FnOnce(Modes) -> Vec<u8>,
    ) {
        let effects = self.desk.write_to_active(bytes_for);
        self.apply(effects);
    }

    pub(in crate::app::running) fn focus_changed(&mut self, focused: bool) {
        self.view.window_focused = focused;
        if focused {
            self.notifier.clear();
            self.set_appearance(window::appearance(&self.window));
        } else {
            self.cancel_drag();
            self.modifiers = ModifiersState::empty();
            self.drop_press();
        }
        if let Some(session) = self.desk.sessions.active(&self.desk.workspace) {
            let reports = session
                .terminal()
                .screen()
                .modes()
                .contains(Modes::FOCUS_EVENTS);
            if reports {
                session.write(if focused { FOCUS_IN } else { FOCUS_OUT });
            }
        }
        self.window.request_redraw();
    }
}

pub(in crate::app::running) fn shortcut_input<'a>(
    event: &'a KeyEvent,
    base: &'a Key,
    modifiers: ModifiersState,
) -> ShortcutInput<'a> {
    ShortcutInput {
        key: &event.logical_key,
        base,
        physical: event.physical_key,
        modifiers,
    }
}

pub(in crate::app::running) fn is_escape(event: &KeyEvent) -> bool {
    event.logical_key == Key::Named(NamedKey::Escape)
}
