use std::path::{Path, PathBuf};

use super::{Instance, InstanceId, Workspace};
use crate::preferences::SshHost;
use crate::session::SessionId;
use crate::theme::{Emblem, Swatch};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabMark {
    pub name: Option<String>,
    pub color: Option<Swatch>,
    pub host: Option<SshHost>,
    pub fill: bool,
    pub editor: Option<PathBuf>,
}

impl TabMark {
    pub(super) fn is_blank(&self) -> bool {
        self.name.is_none()
            && self.color.is_none()
            && self.host.is_none()
            && !self.fill
            && self.editor.is_none()
    }
}

pub fn clean_name(name: &str) -> Option<String> {
    let trimmed = name.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

impl Workspace {
    pub fn tab_name(&self, tab: SessionId) -> Option<&str> {
        self.marks.get(&tab)?.name.as_deref()
    }

    pub fn tab_color(&self, tab: SessionId) -> Option<Swatch> {
        self.marks.get(&tab)?.color
    }

    pub fn tab_fill(&self, tab: SessionId) -> bool {
        self.marks.get(&tab).is_some_and(|mark| mark.fill)
    }

    pub fn set_tab_fill(&mut self, tab: SessionId, fill: bool) {
        self.edit_mark(tab, |mark| mark.fill = fill);
    }

    pub fn set_instance_fill(&mut self, id: InstanceId, fill: bool) {
        self.edit_instance(id, |instance| instance.fill = fill);
    }

    pub fn toggle_even_tabs(&mut self, tab: SessionId) {
        let Some(location) = self.locate(tab) else {
            return;
        };
        if let Some(pane) = self.instances[location.instance]
            .panes
            .get_mut(&location.pane)
        {
            pane.even = !pane.even;
        }
    }

    pub fn toggle_folded(&mut self, id: InstanceId) {
        self.edit_instance(id, |instance| instance.folded = !instance.folded);
    }

    pub fn tint_of(&self, tab: SessionId) -> Option<Swatch> {
        let own = self.tab_color(tab).filter(|_| self.tab_fill(tab));
        own.or_else(|| {
            let instance = &self.instances[self.locate(tab)?.instance];
            instance.color.filter(|_| instance.fill)
        })
    }

    pub fn tab_editor(&self, tab: SessionId) -> Option<&Path> {
        self.marks.get(&tab)?.editor.as_deref()
    }

    pub fn editor_tab(&self, path: &Path) -> Option<SessionId> {
        let open = |tab: &SessionId| self.tab_editor(*tab) == Some(path);
        self.tabs().into_iter().find(open)
    }

    pub fn tab_host(&self, tab: SessionId) -> Option<&SshHost> {
        self.marks.get(&tab)?.host.as_ref()
    }

    pub fn set_tab_host(&mut self, tab: SessionId, host: Option<SshHost>) {
        self.edit_mark(tab, |mark| mark.host = host);
    }

    pub fn rename_tab(&mut self, tab: SessionId, name: &str) {
        let name = clean_name(name);
        self.edit_mark(tab, |mark| mark.name = name);
    }

    pub fn set_tab_color(&mut self, tab: SessionId, color: Option<Swatch>) {
        self.edit_mark(tab, |mark| mark.color = color);
    }

    pub fn rename_instance(&mut self, id: InstanceId, name: &str) {
        let name = clean_name(name).unwrap_or_default();
        self.edit_instance(id, |instance| instance.name = name);
    }

    pub fn set_instance_color(&mut self, id: InstanceId, color: Option<Swatch>) {
        self.edit_instance(id, |instance| instance.color = color);
    }

    pub fn replace_color(&mut self, old: Swatch, new: Swatch) {
        let colors = self.marks.values_mut().map(|mark| &mut mark.color);
        let instances = self
            .instances
            .iter_mut()
            .map(|instance| &mut instance.color);
        for color in colors.chain(instances).filter(|color| **color == Some(old)) {
            *color = Some(new);
        }
    }

    pub fn set_instance_emblem(&mut self, id: InstanceId, emblem: Emblem) {
        self.edit_instance(id, |instance| instance.emblem = emblem);
    }

    pub fn set_instance_folder(&mut self, id: InstanceId, folder: Option<PathBuf>) {
        self.edit_instance(id, |instance| instance.folder = folder);
    }

    pub(super) fn restore_mark(&mut self, tab: SessionId, mark: TabMark) {
        if !mark.is_blank() {
            self.marks.insert(tab, mark);
        }
    }

    pub(super) fn forget_marks(&mut self, tabs: &[SessionId]) {
        for tab in tabs {
            self.marks.remove(tab);
        }
    }

    pub fn instance(&self, id: InstanceId) -> Option<&Instance> {
        self.instances.iter().find(|instance| instance.id == id)
    }

    fn edit_instance(&mut self, id: InstanceId, change: impl FnOnce(&mut Instance)) {
        if let Some(instance) = self.instances.iter_mut().find(|instance| instance.id == id) {
            change(instance);
        }
    }

    fn edit_mark(&mut self, tab: SessionId, change: impl FnOnce(&mut TabMark)) {
        if self.locate(tab).is_none() {
            return;
        }
        let mark = self.marks.entry(tab).or_default();
        change(mark);
        if mark.is_blank() {
            self.marks.remove(&tab);
        }
    }
}
