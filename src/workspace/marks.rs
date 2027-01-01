mod instances;

use super::Workspace;
use crate::preferences::SshHost;
use crate::session::SessionId;
use crate::theme::{Emblem, Swatch};

const LONGEST_RERUN: usize = 1000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabMark {
    pub name: Option<String>,
    pub color: Option<Swatch>,
    pub host: Option<SshHost>,
    pub fill: bool,
    pub emblem: Option<Emblem>,
    pub rerun: Option<String>,
}

impl TabMark {
    pub(super) fn is_blank(&self) -> bool {
        *self == Self::default()
    }
}

pub fn clean_name(name: &str) -> Option<String> {
    let trimmed = name.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

pub fn clean_rerun(line: &str) -> Option<String> {
    let typable = line.chars().count() <= LONGEST_RERUN && !line.chars().any(char::is_control);
    clean_name(line).filter(|_| typable)
}

impl Workspace {
    pub fn tab_mark(&self, tab: SessionId) -> TabMark {
        self.marks.get(&tab).cloned().unwrap_or_default()
    }

    pub fn tab_name(&self, tab: SessionId) -> Option<&str> {
        self.marks.get(&tab)?.name.as_deref()
    }

    pub fn tab_color(&self, tab: SessionId) -> Option<Swatch> {
        self.marks.get(&tab)?.color
    }

    pub fn tab_fill(&self, tab: SessionId) -> bool {
        self.marks.get(&tab).is_some_and(|mark| mark.fill)
    }

    pub fn tab_emblem(&self, tab: SessionId) -> Option<Emblem> {
        self.marks.get(&tab)?.emblem
    }

    pub fn set_tab_emblem(&mut self, tab: SessionId, emblem: Option<Emblem>) {
        self.edit_mark(tab, |mark| mark.emblem = emblem);
    }

    pub fn set_tab_fill(&mut self, tab: SessionId, fill: bool) {
        self.edit_mark(tab, |mark| mark.fill = fill);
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

    pub fn tint_of(&self, tab: SessionId) -> Option<Swatch> {
        let own = self.tab_color(tab).filter(|_| self.tab_fill(tab));
        own.or_else(|| {
            let instance = &self.instances[self.locate(tab)?.instance];
            instance.color.filter(|_| instance.fill)
        })
    }

    pub fn tab_host(&self, tab: SessionId) -> Option<&SshHost> {
        self.marks.get(&tab)?.host.as_ref()
    }

    pub fn set_tab_host(&mut self, tab: SessionId, host: Option<SshHost>) {
        self.edit_mark(tab, |mark| mark.host = host);
    }

    pub fn tab_rerun(&self, tab: SessionId) -> Option<&str> {
        self.marks.get(&tab)?.rerun.as_deref()
    }

    pub fn set_tab_rerun(&mut self, tab: SessionId, line: Option<&str>) {
        let line = line.and_then(clean_rerun);
        self.edit_mark(tab, |mark| mark.rerun = line);
    }

    pub fn rename_tab(&mut self, tab: SessionId, name: &str) {
        let name = clean_name(name);
        self.edit_mark(tab, |mark| mark.name = name);
    }

    pub fn set_tab_color(&mut self, tab: SessionId, color: Option<Swatch>) {
        self.edit_mark(tab, |mark| mark.color = color);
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

    pub(super) fn forget_marks(&mut self, tabs: &[SessionId]) {
        for tab in tabs {
            self.marks.remove(tab);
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
