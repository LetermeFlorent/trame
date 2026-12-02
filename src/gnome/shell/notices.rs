use std::cell::{Cell, RefCell};

use adw::prelude::*;
use trame::desk::Desk;
use trame::host::update::UpdateStatus;
use trame::locale::{Strings, VERSION_SLOT};

pub struct Notices {
    pub banner: adw::Banner,
    pub toasts: adw::ToastOverlay,
    failed: Cell<bool>,
    progress: RefCell<Option<String>>,
}

impl Notices {
    pub fn new(content: &impl IsA<gtk::Widget>) -> Self {
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(content));
        Self {
            banner: adw::Banner::new(""),
            toasts,
            failed: Cell::new(false),
            progress: RefCell::new(None),
        }
    }

    pub fn view(&self, header: &adw::HeaderBar) -> adw::ToolbarView {
        let view = adw::ToolbarView::new();
        view.add_top_bar(header);
        view.add_top_bar(&self.banner);
        view.set_content(Some(&self.toasts));
        view
    }

    pub fn sync(&self, desk: &Desk) {
        let strings = desk.strings;
        let offer = desk.update.offer.as_ref();
        let progress = self.progress.borrow().clone();
        let button = offer
            .filter(|_| progress.is_none())
            .map(|_| strings.restart);
        let title = match (progress, offer) {
            (Some(progress), _) => progress,
            (None, Some(offer)) => offer.label(strings),
            (None, None) if !desk.saver.keeps_session() => sentence(strings.unsaved_session),
            (None, None) => String::new(),
        };
        if self.banner.button_label().as_deref() != button {
            self.banner.set_button_label(button);
        }
        if !title.is_empty() && self.banner.title() != title {
            self.banner.set_title(&title);
        }
        self.banner.set_revealed(!title.is_empty());
        let failed = desk.update.failed;
        if failed && !self.failed.get() {
            let toast = adw::Toast::new(&sentence(strings.update_failed));
            self.toasts.add_toast(toast);
        }
        self.failed.set(failed);
    }

    pub fn set_progress(&self, status: &UpdateStatus, strings: &Strings) {
        *self.progress.borrow_mut() = progress(status, strings);
    }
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
