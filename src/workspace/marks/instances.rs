use std::path::PathBuf;

use super::clean_name;
use crate::theme::{Emblem, Swatch};
use crate::workspace::{Instance, InstanceId, Workspace};

impl Workspace {
    pub fn set_instance_fill(&mut self, id: InstanceId, fill: bool) {
        self.edit_instance(id, |instance| instance.fill = fill);
    }

    pub fn toggle_folded(&mut self, id: InstanceId) {
        self.edit_instance(id, |instance| instance.folded = !instance.folded);
    }

    pub fn rename_instance(&mut self, id: InstanceId, name: &str) {
        let name = clean_name(name).unwrap_or_default();
        self.edit_instance(id, |instance| instance.name = name);
    }

    pub fn set_instance_color(&mut self, id: InstanceId, color: Option<Swatch>) {
        self.edit_instance(id, |instance| instance.color = color);
    }

    pub fn set_instance_emblem(&mut self, id: InstanceId, emblem: Emblem) {
        self.edit_instance(id, |instance| instance.emblem = emblem);
    }

    pub fn set_instance_folder(&mut self, id: InstanceId, folder: Option<PathBuf>) {
        self.edit_instance(id, |instance| instance.folder = folder);
    }

    pub fn instance(&self, id: InstanceId) -> Option<&Instance> {
        self.instances.iter().find(|instance| instance.id == id)
    }

    fn edit_instance(&mut self, id: InstanceId, change: impl FnOnce(&mut Instance)) {
        if let Some(instance) = self.instances.iter_mut().find(|instance| instance.id == id) {
            change(instance);
        }
    }
}
