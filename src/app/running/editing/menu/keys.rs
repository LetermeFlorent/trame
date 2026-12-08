use winit::event::KeyEvent;
use winit::keyboard::{Key, NamedKey};

use winit::keyboard::ModifiersState;

use trame::geometry::Point;
use trame::input::opens_menu;
use trame::session::SessionId;
use trame::ui::Hit;
use trame::ui::frame::{EditAnchor, EditTarget, PaneFrame};

use super::{Menu, Running};

impl Running {
    pub(in crate::app::running) fn menu_key(&mut self, exiting: bool, event: &KeyEvent) -> bool {
        let Some(menu) = self.menu.as_mut() else {
            let busy = self.editing.is_some() || self.settings.is_some();
            return key_opens(&event.logical_key, self.modifiers, busy) && self.open_key_menu();
        };
        let rows = self.frame.menu.as_ref().map_or(0, |frame| frame.rows.len());
        let chosen = menu.chosen;
        match &event.logical_key {
            Key::Named(NamedKey::ArrowDown) => menu.chosen = step(chosen, false, rows),
            Key::Named(NamedKey::ArrowUp) => menu.chosen = step(chosen, true, rows),
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                let entry = self
                    .frame
                    .menu
                    .as_ref()
                    .and_then(|frame| frame.rows.get(chosen?));
                let hit = entry.map(|row| Hit::MenuEntry(row.entry));
                if let Some(menu) = self.menu.take().filter(|_| hit.is_some()) {
                    self.choose(exiting, menu, hit);
                }
            }
            key if *key == Key::Named(NamedKey::Escape) || opens_menu(key, self.modifiers) => {
                self.menu = None
            }
            _ => return true,
        }
        self.changed();
        true
    }

    fn open_key_menu(&mut self) -> bool {
        let found = self
            .frame
            .panes
            .iter()
            .find(|pane| pane.focused)
            .and_then(|pane| key_spot(pane).map(|(id, at)| (pane.id, id, at)));
        let Some((pane, id, at)) = found else {
            return false;
        };
        self.editing = None;
        self.menu = Some(Menu {
            target: EditTarget::Tab(id),
            anchor: EditAnchor::Strip(pane),
            at,
            adding: false,
            chosen: Some(0),
            folder: None,
        });
        self.changed();
        true
    }
}

fn key_opens(key: &Key, modifiers: ModifiersState, busy: bool) -> bool {
    !busy && opens_menu(key, modifiers)
}

fn key_spot(pane: &PaneFrame) -> Option<(SessionId, Point)> {
    let id = pane.active?;
    let tab = pane.strip.tabs.iter().find(|tab| tab.id == id);
    let corner = tab.map_or(pane.strip.rect, |tab| tab.rect);
    Some((id, Point::new(corner.x, corner.bottom())))
}

fn step(chosen: Option<usize>, back: bool, rows: usize) -> Option<usize> {
    let last = rows.checked_sub(1)?;
    let Some(index) = chosen else {
        return Some(0);
    };
    let by = if back { last } else { 1 };
    Some((index + by) % rows)
}

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;
