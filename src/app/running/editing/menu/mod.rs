mod choose;
mod keys;

use std::path::PathBuf;

use winit::event::{ElementState, MouseButton};

use trame::geometry::Point;
use trame::input::Command;
use trame::ui::frame::{EditAnchor, EditTarget, MenuEntry, MenuRequest};
use trame::workspace::PaneId;

use super::{Running, target_of};

pub(in super::super) struct Menu {
    target: EditTarget,
    anchor: EditAnchor,
    at: Point,
    adding: bool,
    chosen: Option<usize>,
    folder: Option<PathBuf>,
}

impl Running {
    pub(in super::super) fn menu_button(
        &mut self,
        exiting: bool,
        state: ElementState,
        button: MouseButton,
    ) -> bool {
        let Some(point) = self
            .pointer
            .position
            .filter(|_| state == ElementState::Pressed)
        else {
            return false;
        };
        let hit = self.frame.hit(point, false);
        let was_open = self.menu.is_some();
        if let Some(menu) = self.menu.take() {
            self.choose(exiting, menu, hit);
        }
        let hit = hit.filter(|_| button == MouseButton::Right);
        let folder = hit.and_then(|hit| self.tree_folder(hit));
        let target = match &folder {
            Some(_) => self.files_target(),
            None => hit.and_then(target_of),
        };
        if let Some((target, anchor)) = target {
            self.editing = None;
            self.menu = Some(Menu {
                target,
                anchor,
                at: point,
                adding: false,
                chosen: None,
                folder,
            });
        }
        let handled = was_open || target.is_some();
        if handled {
            self.changed();
        }
        handled
    }

    pub(in super::super) fn open_adding_menu(&mut self, exiting: bool, pane: PaneId) {
        self.desk.focus_pane(pane);
        let found = self
            .frame
            .panes
            .iter()
            .find(|frame| frame.id == pane)
            .and_then(|frame| Some((frame.active?, frame.adding_menu_at())));
        let Some((tab, at)) = found else {
            return self.command(exiting, Command::NewTab);
        };
        self.editing = None;
        self.menu = Some(Menu {
            target: EditTarget::Tab(tab),
            anchor: EditAnchor::Strip(pane),
            at,
            adding: true,
            chosen: None,
            folder: None,
        });
        self.changed();
    }

    pub(in super::super) fn place_menu(&mut self) {
        let Some(menu) = &self.menu else {
            return;
        };
        let strings = self.desk.strings;
        let entries = match (menu.adding, &menu.folder) {
            (true, _) => MenuEntry::adding(strings).to_vec(),
            (false, Some(_)) => MenuEntry::files(strings).to_vec(),
            (false, None) => MenuEntry::editing(menu.target, strings),
        };
        let request = MenuRequest {
            at: menu.at,
            entries: &entries,
            chosen: menu.chosen,
        };
        self.frame.place_menu(&mut self.text, &request);
    }
}
