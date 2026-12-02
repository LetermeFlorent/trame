use crate::locale::{ALIAS_SLOT, COUNT_SLOT};

use super::Closing;
use crate::desk::Desk;

const ABOUT_TITLE: &str = concat!("trame ", env!("CARGO_PKG_VERSION"));
const ABOUT_BODY: &str = concat!(
    env!("CARGO_PKG_DESCRIPTION"),
    "\n",
    env!("CARGO_PKG_HOMEPAGE")
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirm {
    Close,
    Restart,
    Remove,
    Paste,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub title: String,
    pub body: String,
    pub confirm: Confirm,
}

impl Question {
    fn about() -> Self {
        Self {
            title: ABOUT_TITLE.to_owned(),
            body: ABOUT_BODY.to_owned(),
            confirm: Confirm::Close,
        }
    }
}

impl Desk {
    pub fn question(&self) -> Option<Question> {
        let strings = self.strings;
        let closing = self.closing.as_ref()?;
        match closing {
            Closing::Forget(host) => Some(Question {
                title: strings.remove_question.replace(ALIAS_SLOT, host.alias()?),
                body: strings.hand_written.to_owned(),
                confirm: Confirm::Remove,
            }),
            Closing::Paste(pending) => Some(Question {
                title: strings.paste_question.to_owned(),
                body: pending.body.clone(),
                confirm: Confirm::Paste,
            }),
            Closing::About => Some(Question::about()),
            Closing::Update => self.update_question(),
            Closing::Window | Closing::Instance(_) => self.close_question(closing),
        }
    }

    fn update_question(&self) -> Option<Question> {
        let offer = self.update.offer.as_ref()?;
        Some(Question {
            title: offer.question(self.strings),
            body: self.strings.update_restarts.to_owned(),
            confirm: Confirm::Restart,
        })
    }

    fn close_question(&self, closing: &Closing) -> Option<Question> {
        let count = self.tabs_closing(closing);
        let title = match closing {
            Closing::Instance(_) => self.strings.close_instance,
            _ => self.strings.close_window,
        };
        (count > 0).then(|| Question {
            title: title.to_owned(),
            body: self
                .strings
                .tabs_will_close
                .replace(COUNT_SLOT, &count.to_string()),
            confirm: Confirm::Close,
        })
    }
}
