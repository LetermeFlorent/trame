use trame::desk::Closing;
use trame::input::Command;
use trame::ui::Hit;
use trame::ui::frame::{EditAnchor, EditTarget, MenuEntry};

use super::{Menu, Running};

impl Running {
    pub(super) fn choose(&mut self, exiting: bool, menu: Menu, hit: Option<Hit>) {
        match hit {
            Some(Hit::Menu) => self.menu = Some(menu),
            Some(Hit::MenuEntry(MenuEntry::NewTab)) => {
                if let EditAnchor::Strip(pane) = menu.anchor {
                    self.desk.focus_pane(pane);
                }
                self.command(exiting, Command::NewTab);
            }
            Some(Hit::MenuEntry(MenuEntry::SplitRight)) => {
                self.split(exiting, menu.target, Command::SplitRight)
            }
            Some(Hit::MenuEntry(MenuEntry::SplitDown)) => {
                self.split(exiting, menu.target, Command::SplitDown)
            }
            Some(Hit::MenuEntry(MenuEntry::Close)) => self.close_target(exiting, menu.target),
            Some(Hit::MenuEntry(entry @ (MenuEntry::NewFile | MenuEntry::NewFolder))) => {
                if let Some(folder) = menu.folder {
                    self.start_create(menu.target, folder, entry == MenuEntry::NewFolder);
                }
            }
            Some(Hit::MenuEntry(entry)) => self.start_edit(menu.target, menu.anchor, entry),
            _ => {}
        }
    }

    fn split(&mut self, exiting: bool, target: EditTarget, command: Command) {
        if let EditTarget::Tab(id) = target {
            self.desk.workspace.activate_tab(id);
        }
        self.command(exiting, command);
    }

    fn close_target(&mut self, exiting: bool, target: EditTarget) {
        match target {
            EditTarget::Instance(id) => self.ask_close(Closing::Instance(id)),
            EditTarget::Tab(id) => {
                let effects = self.desk.close_tab(exiting, id);
                self.apply(effects);
            }
        }
    }
}
