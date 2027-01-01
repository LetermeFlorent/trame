use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::session::SessionId;

use super::Desk;

const QUIET_FOR: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alert {
    pub tab: String,
    pub title: String,
    pub body: String,
}

#[derive(Default)]
pub(super) struct Alerts {
    sent: HashMap<SessionId, Instant>,
}

impl Alerts {
    fn due(&mut self, id: SessionId, now: Instant) -> bool {
        self.sent.retain(|_, at| now < *at + QUIET_FOR);
        if self.sent.contains_key(&id) {
            return false;
        }
        self.sent.insert(id, now);
        true
    }
}

impl Desk {
    pub fn take_alert(&mut self, id: SessionId, seen: bool, now: Instant) -> Option<Alert> {
        let session = self.sessions.get(id)?;
        let name = self.workspace.tab_name(id).map(str::to_owned);
        let message = session.terminal().screen_mut().take_attention()?;
        if seen || !self.preferences.notify_waiting || !self.alerts.due(id, now) {
            return None;
        }
        let body = match message.is_empty() {
            true => self.strings.waiting_notice.to_owned(),
            false => message,
        };
        Some(Alert {
            tab: session.tab().to_owned(),
            title: name.unwrap_or_else(|| session.label()),
            body,
        })
    }

    pub fn alerts_seen(&mut self) {
        self.alerts.sent.clear();
    }

    pub fn show_tab(&mut self, tab: &str) -> bool {
        let Some(id) = self.sessions.in_tab(tab) else {
            return false;
        };
        self.workspace.activate_tab(id);
        true
    }
}
