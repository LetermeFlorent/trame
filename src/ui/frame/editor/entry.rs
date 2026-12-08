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
    NewFile,
    NewFolder,
}

impl MenuEntry {
    pub fn adding(strings: &Strings) -> [(MenuEntry, &'static str); 2] {
        [MenuEntry::NewTab, MenuEntry::Ssh].map(|entry| (entry, entry.label(strings)))
    }

    pub fn files(strings: &Strings) -> [(MenuEntry, &'static str); 2] {
        [MenuEntry::NewFile, MenuEntry::NewFolder].map(|entry| (entry, entry.label(strings)))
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
            MenuEntry::SplitRight => action_label(strings, Command::SplitRight),
            MenuEntry::SplitDown => action_label(strings, Command::SplitDown),
            MenuEntry::Close => strings.close,
            MenuEntry::NewFile => strings.new_file,
            MenuEntry::NewFolder => strings.new_folder,
        }
    }
}

fn action_label(strings: &Strings, command: Command) -> &'static str {
    ACTIONS
        .iter()
        .position(|known| *known == command)
        .and_then(|index| strings.keys.actions.get(index).copied())
        .unwrap_or_default()
}
