use std::collections::VecDeque;
use std::path::PathBuf;

use crate::desk::saved::existing_or_home;
use crate::desk::{Desk, Effects};
use crate::preferences::Recall;
use crate::session::{MAX_TRANSCRIPT_BYTES, SessionId, TranscriptCopy};
use crate::workspace::{TabMark, TabPlace};

use super::Starting;

const MAX_CLOSED: usize = 10;

struct ClosedTab {
    place: TabPlace,
    mark: TabMark,
    cwd: Option<PathBuf>,
    key: Option<String>,
    text: Option<Vec<u8>>,
}

#[derive(Default)]
pub struct ClosedTabs(VecDeque<ClosedTab>);

impl ClosedTabs {
    pub fn forget_texts(&mut self) {
        for tab in &mut self.0 {
            tab.text = None;
        }
    }

    fn push(&mut self, tab: ClosedTab) {
        self.0.push_back(tab);
        if self.0.len() > MAX_CLOSED {
            self.0.pop_front();
        }
    }
}

impl Desk {
    pub(super) fn remember_closed(&mut self, tabs: &[SessionId]) {
        if self.quitting() {
            return;
        }
        for id in tabs.iter().take(MAX_CLOSED).rev() {
            let Some(place) = self.workspace.place_of(*id) else {
                continue;
            };
            self.closed.push(ClosedTab {
                place,
                mark: self.workspace.tab_mark(*id),
                cwd: self.sessions.cwd(*id),
                key: self.transcripts.key(*id).map(str::to_owned),
                text: self.text_of(*id),
            });
        }
    }

    pub(in crate::desk) fn reopen_tab(&mut self) -> Effects {
        let Some(closed) = self.closed.0.pop_back() else {
            return Effects::default();
        };
        let id = self.sessions.reserve();
        self.workspace.put_back(id, closed.place);
        self.workspace.mark_tab(id, closed.mark);
        self.transcripts.adopt(id, closed.key.as_deref());
        self.queue_starts(vec![Starting {
            id,
            cwd: existing_or_home(closed.cwd),
            text: closed.text,
        }])
    }

    fn text_of(&self, id: SessionId) -> Option<Vec<u8>> {
        if !self.preferences.recalls(Recall::Text) {
            return None;
        }
        match self.sessions.get(id) {
            Some(session) => {
                let copy = TranscriptCopy::of(&session.terminal());
                Some(copy.encode(MAX_TRANSCRIPT_BYTES))
            }
            None => self.transcripts.read(self.transcripts.key(id)?),
        }
    }
}
