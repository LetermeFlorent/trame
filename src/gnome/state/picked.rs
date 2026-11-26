use std::path::PathBuf;

use trame::desk::{Edit, FolderTarget};
use trame::ui::frame::EditTarget;
use trame::workspace::InstanceId;

use super::WindowState;

impl WindowState {
    pub fn edit(&mut self, target: EditTarget, edit: Edit) {
        let effects = self.desk.commit(target, edit);
        self.apply(effects);
        self.relayout();
    }

    pub fn folder_picked(&mut self, target: FolderTarget, folder: PathBuf) {
        let effects = self.desk.folder_picked(target, folder);
        self.apply(effects);
        self.relayout();
    }

    pub fn icon_picked(&mut self, id: InstanceId, image: u64) {
        let effects = self.desk.icon_picked(id, image);
        self.apply(effects);
        self.relayout();
    }

    pub fn name_of(&self, target: EditTarget) -> String {
        match target {
            EditTarget::Tab(id) => self.tab_title(id),
            EditTarget::Instance(id) => self
                .desk
                .workspace
                .instance(id)
                .map(|i| i.shown_name(self.desk.strings.instance_name).into_owned())
                .unwrap_or_default(),
        }
    }
}
