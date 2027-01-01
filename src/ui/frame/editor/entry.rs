use super::EditTarget;
use crate::input::{ACTIONS, Command};
use crate::locale::Strings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEntry {
    Rename,
    Color,
    Icon,
    Folder,
    Ssh,
    NewTab,
    SplitRight,
    SplitDown,
    Close,
}

impl MenuEntry {
    pub fn adding(strings: &Strings) -> [(MenuEntry, &'static str); 2] {
        [MenuEntry::NewTab, MenuEntry::Ssh].map(|entry| (entry, entry.label(strings)))
    }

    pub fn editing(target: EditTarget, strings: &Strings) -> Vec<(MenuEntry, &'static str)> {
        let shown: &[MenuEntry] = match target {
            EditTarget::Tab(_) => &[
                MenuEntry::Rename,
                MenuEntry::Color,
                MenuEntry::Folder,
                MenuEntry::Ssh,
                MenuEntry::SplitRight,
                MenuEntry::SplitDown,
                MenuEntry::Close,
            ],
            EditTarget::Instance(_) => &[
                MenuEntry::Rename,
                MenuEntry::Color,
                MenuEntry::Icon,
                MenuEntry::Folder,
                MenuEntry::Ssh,
                MenuEntry::Close,
            ],
        };
        shown
            .iter()
            .map(|entry| (*entry, entry.label(strings)))
            .collect()
    }

    pub fn label(self, strings: &Strings) -> &'static str {
        match self {
            MenuEntry::Rename => strings.rename,
            MenuEntry::Color => strings.change_color,
            MenuEntry::Icon => strings.change_icon,
            MenuEntry::Folder => strings.change_folder,
            MenuEntry::Ssh => strings.ssh_connection,
            MenuEntry::NewTab => strings.new_tab,
            MenuEntry::SplitRight => command_name(strings, Command::SplitRight),
            MenuEntry::SplitDown => command_name(strings, Command::SplitDown),
            MenuEntry::Close => strings.close,
        }
    }
}

pub fn command_name(strings: &Strings, command: Command) -> &'static str {
    ACTIONS
        .iter()
        .position(|known| *known == command)
        .and_then(|index| strings.keys.actions.get(index).copied())
        .unwrap_or_default()
}
