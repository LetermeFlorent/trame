use std::cell::RefCell;

use trame::log_error;
use trame::session::SessionId;

use super::Running;

impl Running {
    pub(in crate::app::running) fn copy_selection(&self) {
        if let Some(id) = self.active_document() {
            return self.copy_document(id);
        }
        let session = self.desk.sessions.active(&self.desk.workspace);
        let text = session.and_then(|session| session.terminal().screen().selected_text());
        if let Some(text) = text {
            self.copied.write(&text);
        }
    }

    pub(super) fn copy_primary(&mut self, id: SessionId) {
        let session = self.desk.sessions.get(id);
        let text = session.and_then(|session| session.terminal().screen().selected_text());
        if let Some(text) = text.filter(|text| !text.is_empty()) {
            self.selecting.primary.write(text);
        }
    }

    pub(super) fn paste_primary(&mut self) {
        if let Some(text) = self.selecting.primary.read() {
            let effects = self.desk.paste(text);
            self.apply(effects);
        }
    }

    pub(in crate::app::running) fn forward_clipboard(&self, id: SessionId) {
        let session = self.desk.sessions.get(id);
        let text = session.and_then(|session| session.terminal().screen_mut().take_clipboard());
        let focused = self.view.window_focused && self.desk.workspace.active_tab() == Some(id);
        if let Some(text) = text.filter(|_| focused) {
            self.copied.write(&text);
        }
    }

    pub(in crate::app::running) fn forward_attention(&mut self, id: SessionId) {
        let Some(session) = self.desk.sessions.get(id) else {
            return;
        };
        let Some(message) = session.terminal().screen_mut().take_attention() else {
            return;
        };
        let seen = self.view.window_focused && self.pane_showing(id).is_some();
        if seen || !self.desk.preferences.notify_waiting {
            return;
        }
        let body = match message.is_empty() {
            true => self.desk.strings.waiting_notice,
            false => &message,
        };
        let title = session.label();
        self.notifier.show(&self.window, &title, body);
    }
}

#[derive(Default)]
pub(in crate::app::running) struct Copied(RefCell<Option<arboard::Clipboard>>);

impl Copied {
    pub(in crate::app::running) fn write(&self, text: &str) {
        let mut kept = self.0.borrow_mut();
        let opened = match kept.take() {
            Some(clipboard) => Ok(clipboard),
            None => arboard::Clipboard::new(),
        };
        let written = opened.and_then(|mut clipboard| {
            clipboard.set_text(text)?;
            Ok(clipboard)
        });
        match written {
            Ok(clipboard) => *kept = Some(clipboard),
            Err(error) => log_error!("the clipboard could not be written: {error}"),
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
#[derive(Default)]
pub(super) struct Primary {
    clipboard: Option<arboard::Clipboard>,
    unsupported: bool,
}

#[cfg(all(unix, not(target_os = "macos")))]
impl Primary {
    fn clipboard(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.clipboard.is_none() && !self.unsupported {
            match arboard::Clipboard::new() {
                Ok(clipboard) => self.clipboard = Some(clipboard),
                Err(error) => self.give_up(&error),
            }
        }
        self.clipboard.as_mut()
    }

    fn give_up(&mut self, error: &arboard::Error) {
        log_error!("the primary selection is not available: {error}");
        self.clipboard = None;
        self.unsupported = true;
    }

    fn write(&mut self, text: String) {
        use arboard::{LinuxClipboardKind, SetExtLinux};
        let Some(clipboard) = self.clipboard() else {
            return;
        };
        let written = clipboard
            .set()
            .clipboard(LinuxClipboardKind::Primary)
            .text(text);
        match written {
            Ok(()) => {}
            Err(error @ arboard::Error::ClipboardNotSupported) => self.give_up(&error),
            Err(error) => log_error!("the primary selection could not be written: {error}"),
        }
    }

    fn read(&mut self) -> Option<String> {
        use arboard::{GetExtLinux, LinuxClipboardKind};
        let read = self
            .clipboard()?
            .get()
            .clipboard(LinuxClipboardKind::Primary)
            .text();
        match read {
            Ok(text) => Some(text),
            Err(arboard::Error::ContentNotAvailable) => None,
            Err(error @ arboard::Error::ClipboardNotSupported) => {
                self.give_up(&error);
                None
            }
            Err(error) => {
                log_error!("the primary selection could not be read: {error}");
                None
            }
        }
    }
}

#[cfg(not(all(unix, not(target_os = "macos"))))]
#[derive(Default)]
pub(super) struct Primary(Option<String>);

#[cfg(not(all(unix, not(target_os = "macos"))))]
impl Primary {
    fn write(&mut self, text: String) {
        self.0 = Some(text);
    }

    fn read(&mut self) -> Option<String> {
        self.0.clone()
    }
}
