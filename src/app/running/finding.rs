use winit::event::KeyEvent;
use winit::keyboard::{Key, NamedKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;

use trame::input::{Command, TextField};
use trame::term::Step;
use trame::ui::Hit;
use trame::ui::frame::{FindPart, FinderRequest, command_name};

use super::Running;
use super::keys::read_clipboard;

#[derive(Default)]
pub(super) struct Finding {
    field: TextField,
    typing: bool,
}

impl Running {
    pub(super) fn open_find(&mut self) {
        self.desk.open_search();
        self.finding.field.select_all();
        self.finding.typing = true;
    }

    pub(super) fn close_find(&mut self) {
        self.desk.close_search();
        self.finding.typing = false;
    }

    pub(super) fn typing_search(&self) -> bool {
        self.finding.typing
    }

    pub(super) fn place_finder(&mut self) {
        if !self.desk.finder.is_open() {
            return;
        }
        self.desk.follow_search();
        let request = FinderRequest {
            field: &self.finding.field,
            typing: self.finding.typing,
            hint: command_name(self.desk.strings, Command::Find),
            count: &self.desk.search_count(),
            found: self.desk.search_found(),
        };
        self.frame.place_finder(&mut self.text, &request);
    }

    pub(super) fn find_press(&mut self, hit: Option<Hit>) {
        if self.desk.finder.is_open() {
            self.finding.typing = matches!(hit, Some(Hit::Find(_)));
        }
    }

    pub(super) fn find_click(&mut self, part: FindPart) {
        match part {
            FindPart::Older => self.find_step(Step::Older),
            FindPart::Newer => self.find_step(Step::Newer),
            FindPart::Close => self.close_find(),
            FindPart::Field | FindPart::Bar => {}
        }
    }

    fn find_step(&mut self, step: Step) {
        self.desk.step_search(step);
        if let Some(id) = self.desk.workspace.active_tab() {
            self.motion.stop_scroll(id);
        }
    }

    pub(super) fn find_key(&mut self, event: &KeyEvent) -> bool {
        if !self.finding.typing {
            return false;
        }
        let before = self.finding.field.text().to_owned();
        let taken = self.find_named(event) || self.find_typed(event);
        if self.finding.field.text() != before {
            self.desk.search(self.finding.field.text());
            if let Some(id) = self.desk.workspace.active_tab() {
                self.motion.stop_scroll(id);
            }
        }
        if taken {
            self.changed();
        }
        taken
    }

    fn find_named(&mut self, event: &KeyEvent) -> bool {
        let Key::Named(key) = event.logical_key else {
            return false;
        };
        let modifiers = self.modifiers;
        if modifiers.control_key() || modifiers.alt_key() || modifiers.super_key() {
            return false;
        }
        let field = &mut self.finding.field;
        match key {
            NamedKey::Escape => self.close_find(),
            NamedKey::Enter if modifiers.shift_key() => self.find_step(Step::Newer),
            NamedKey::Enter | NamedKey::ArrowUp => self.find_step(Step::Older),
            NamedKey::ArrowDown => self.find_step(Step::Newer),
            NamedKey::Backspace => field.backspace(),
            NamedKey::Delete => field.delete(),
            NamedKey::ArrowLeft => field.left(),
            NamedKey::ArrowRight => field.right(),
            NamedKey::Home => field.home(),
            NamedKey::End => field.end(),
            NamedKey::Tab => {}
            _ => return false,
        }
        true
    }

    fn find_typed(&mut self, event: &KeyEvent) -> bool {
        match self.shortcut_for(event) {
            Some(Command::Paste) => {
                if let Some(text) = read_clipboard() {
                    self.finding.field.insert(&text);
                }
                return true;
            }
            Some(_) => return false,
            None => {}
        }
        let modifiers = self.modifiers;
        let types = !modifiers.super_key() && (!modifiers.control_key() || modifiers.alt_key());
        if let Some(typed) = event.text_with_all_modifiers().filter(|_| types) {
            self.finding.field.insert(typed);
        }
        true
    }
}
