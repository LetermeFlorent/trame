use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::PathBuf;

use crate::desk::{Desk, Effect, Effects, ShellStart, Waiting};
use crate::files::home_dir;
use crate::log_error;
use crate::preferences::Recall;
use crate::session::SessionId;
use crate::session::pty::kept_names;
use crate::workspace::{Snapshot, TabMark, TabSnapshot, Workspace};

type SavedTabs = HashMap<SessionId, TabSnapshot>;

impl Desk {
    pub fn restore(&mut self, saved: Option<&Snapshot>) -> bool {
        let Some(saved) = saved.and_then(Snapshot::recalled) else {
            return false;
        };
        let mut tabs = SavedTabs::new();
        let sessions = &mut self.sessions;
        let restored = Workspace::restore(&saved, &mut |tab| {
            let id = sessions.reserve();
            tabs.insert(id, tab.clone());
            id
        });
        match restored {
            Ok(workspace) => {
                self.workspace = workspace;
                self.workspace.set_numbering(self.preferences.numbering);
            }
            Err(error) => {
                log_error!("{error}, starting a fresh session");
                return false;
            }
        }
        self.defer_restored(tabs, saved.resume);
        true
    }

    pub fn settle_restore(&mut self) -> bool {
        if self.workspace.is_empty() {
            return false;
        }
        self.saver.baseline(&self.workspace);
        true
    }

    fn defer_restored(&mut self, mut tabs: SavedTabs, resume: bool) {
        let keeps_text = resume || self.preferences.recalls(Recall::Text);
        for id in self.workspace.tabs() {
            let saved = tabs.remove(&id).unwrap_or_default();
            let transcript = saved.transcript.clone().filter(|_| keeps_text);
            self.transcripts.adopt(id, saved.transcript.as_deref());
            if let Some(name) = &saved.live
                && self.revive(id, name, transcript.as_deref())
            {
                continue;
            }
            self.sessions
                .defer(id, existing_or_home(saved.cwd), Waiting { transcript });
        }
    }

    pub fn adopt_live(&mut self, mut marks: HashMap<String, TabMark>) -> Effects {
        let mut adopted = false;
        for name in kept_names() {
            if self.sessions.holds_live(&name) {
                continue;
            }
            let id = self.sessions.reserve();
            let start = self.live_start(&[]);
            if self.sessions.attach(id, &name, &start).is_ok() {
                self.workspace.add_tab(id);
                self.workspace
                    .mark_tab(id, marks.remove(&name).unwrap_or_default());
                self.watch_joined(id);
                adopted = true;
            }
        }
        match adopted {
            true => Effects::from([Effect::Relayout, Effect::Changed]),
            false => Effects::default(),
        }
    }

    fn revive(&mut self, id: SessionId, name: &str, transcript: Option<&str>) -> bool {
        let text = transcript.and_then(|key| self.transcripts.read(key));
        let start = self.live_start(text.as_deref().unwrap_or_default());
        if let Err(error) = self.sessions.attach(id, name, &start) {
            if !matches!(error.kind(), ErrorKind::NotFound | ErrorKind::Unsupported) {
                log_error!("a live shell could not be joined again: {error}");
            }
            return false;
        }
        self.watch_joined(id);
        true
    }

    fn live_start<'a>(&self, transcript: &'a [u8]) -> ShellStart<'a> {
        ShellStart {
            cwd: None,
            size: (0, 0),
            colors: self.theme.reported_colors(),
            transcript,
        }
    }
}

pub(in crate::desk) fn existing_or_home(saved: Option<PathBuf>) -> Option<PathBuf> {
    match saved {
        Some(path) if path.is_dir() => Some(path),
        Some(_) => home_dir(),
        None => None,
    }
}
