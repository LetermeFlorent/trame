use std::collections::HashMap;

use super::{NodeSnapshot, Snapshot, TabSnapshot};
use crate::preferences::SshHost;
use crate::workspace::{TabMark, clean_name, clean_rerun};

impl Snapshot {
    pub fn live_marks(&self) -> HashMap<String, TabMark> {
        let mut tabs = Vec::new();
        for instance in &self.instances {
            instance.root.gather(&mut tabs);
        }
        tabs.into_iter()
            .filter_map(|tab| Some((tab.live.clone()?, tab.mark())))
            .collect()
    }
}

impl NodeSnapshot {
    fn gather<'a>(&'a self, tabs: &mut Vec<&'a TabSnapshot>) {
        match self {
            Self::Pane(pane) => tabs.extend(&pane.tabs),
            Self::Split { children, .. } => {
                for child in children {
                    child.gather(tabs);
                }
            }
        }
    }
}

impl TabSnapshot {
    pub(super) fn mark(&self) -> TabMark {
        TabMark {
            name: self.title.as_deref().and_then(clean_name),
            color: self.color,
            host: self.ssh.clone().filter(SshHost::is_valid),
            fill: self.fill,
            emblem: self.emblem,
            rerun: self.rerun.as_deref().and_then(clean_rerun),
        }
    }
}
