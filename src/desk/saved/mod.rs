mod restore;
mod text;

use std::time::Instant;

use crate::preferences::Recall;
use crate::session::SessionId;
use crate::workspace::{Snapshot, TabSnapshot, WindowSnapshot};

use super::{Desk, Effect, Effects, Outcome};
pub(super) use restore::existing_or_home;

impl Desk {
    pub fn save_deadline(
        &mut self,
        now: Instant,
        window: impl FnOnce() -> Option<WindowSnapshot>,
    ) -> Outcome<Option<Instant>> {
        let kept = self.saver.keeps_session();
        self.saver.settle();
        self.saver.watch(&self.workspace);
        if self.saver.due(now).is_some_and(|due| due <= now) {
            let snapshot = self.snapshot(false, window());
            self.saver.save_later(&snapshot);
        }
        Outcome {
            value: self.saver.due(now),
            effects: self.saver_changed(kept),
        }
    }

    pub fn save_session(&mut self, resume: bool, window: Option<WindowSnapshot>) -> Effects {
        let kept = self.saver.keeps_session();
        let snapshot = self.snapshot(resume, window);
        self.saver.save(&snapshot);
        self.saver_changed(kept)
    }

    fn saver_changed(&self, kept: bool) -> Effects {
        if self.saver.keeps_session() != kept {
            return Effect::Changed.into();
        }
        Effects::default()
    }

    fn snapshot(&mut self, resume: bool, window: Option<WindowSnapshot>) -> Snapshot {
        self.transcripts.assign(&self.workspace.tabs());
        let sessions = &self.sessions;
        let transcripts = &self.transcripts;
        let workspace = &self.workspace;
        let keeps_text = resume || self.preferences.recalls(Recall::Text);
        let keeps_remote = self.preferences.keep_remote_tasks;
        let describe = |id: SessionId| TabSnapshot {
            cwd: sessions.cwd(id),
            transcript: transcripts
                .key(id)
                .filter(|_| keeps_text || (keeps_remote && workspace.tab_host(id).is_some()))
                .map(str::to_owned),
            live: sessions.live(id),
            ..TabSnapshot::default()
        };
        let mut snapshot = self.workspace.snapshot(self.preferences.clone(), &describe);
        snapshot.resume = resume;
        snapshot.window = self.saver.remember_window(window);
        snapshot
    }
}
