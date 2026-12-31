use std::cell::{Cell, RefCell};

use adw::prelude::*;
use trame::desk::Desk;
use trame::host::update::UpdateStatus;
use trame::locale::{Strings, VERSION_SLOT};

use crate::gnome::sidebar::{News, Notice};

const UPDATE_ICON: &str = "software-update-available-symbolic";
const UNSAVED_ICON: &str = "dialog-warning-symbolic";

pub struct Notices {
    pub toasts: adw::ToastOverlay,
    pub spare: Notice,
    failed: Cell<bool>,
    progress: RefCell<Option<String>>,
}

impl Notices {
    pub fn new(content: &impl IsA<gtk::Widget>, spare: Notice) -> Self {
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(content));
        Self {
            toasts,
            spare,
            failed: Cell::new(false),
            progress: RefCell::new(None),
        }
    }

    pub fn view(&self, header: &adw::HeaderBar) -> adw::ToolbarView {
        let view = adw::ToolbarView::new();
        view.add_top_bar(header);
        view.set_content(Some(&self.toasts));
        view
    }

    pub fn sync(&self, desk: &Desk, side: &Notice, side_shown: bool) {
        let news = news(desk, self.progress.borrow().as_deref());
        side.show(news.as_ref());
        self.spare.show(news.as_ref().filter(|_| !side_shown));
        let failed = desk.update.failed;
        if failed && !self.failed.get() {
            let toast = adw::Toast::new(&sentence(desk.strings.update_failed));
            self.toasts.add_toast(toast);
        }
        self.failed.set(failed);
    }

    pub fn set_progress(&self, status: &UpdateStatus, strings: &Strings) {
        *self.progress.borrow_mut() = progress(status, strings);
    }
}

pub(super) fn news(desk: &Desk, progress: Option<&str>) -> Option<News> {
    let strings = desk.strings;
    let (icon, text, answers) = match (progress, &desk.update.offer) {
        (Some(progress), _) => (UPDATE_ICON, progress.to_owned(), false),
        (None, Some(offer)) => (UPDATE_ICON, offer.label(strings), true),
        (None, None) if !desk.saver.keeps_session() => {
            (UNSAVED_ICON, sentence(strings.unsaved_session), false)
        }
        (None, None) => return None,
    };
    Some(News {
        icon,
        text,
        answers,
    })
}

pub(super) fn progress(status: &UpdateStatus, strings: &Strings) -> Option<String> {
    match status {
        UpdateStatus::Checking => Some(strings.checking_updates.to_owned()),
        UpdateStatus::Downloading { version, percent } => Some(format!(
            "{} {percent}%",
            strings.downloading_version.replace(VERSION_SLOT, version)
        )),
        UpdateStatus::Installing(version) => {
            Some(strings.installing_version.replace(VERSION_SLOT, version))
        }
        _ => None,
    }
}

pub fn sentence(text: &str) -> String {
    let first = text.chars().next().map_or(0, char::len_utf8);
    text[..first].to_uppercase() + &text[first..]
}
