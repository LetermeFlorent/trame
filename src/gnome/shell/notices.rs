use std::cell::Cell;

use adw::prelude::*;
use trame::desk::Desk;

pub struct Notices {
    pub banner: adw::Banner,
    pub toasts: adw::ToastOverlay,
    failed: Cell<bool>,
}

impl Notices {
    pub fn new(content: &impl IsA<gtk::Widget>) -> Self {
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(content));
        Self {
            banner: adw::Banner::new(""),
            toasts,
            failed: Cell::new(false),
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
        let title = match offer {
            Some(offer) => offer.label(strings),
            None if !desk.saver.keeps_session() => sentence(strings.unsaved_session),
            None => String::new(),
        };
        let button = offer.map(|_| strings.restart);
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
}

pub fn sentence(text: &str) -> String {
    let first = text.chars().next().map_or(0, char::len_utf8);
    text[..first].to_uppercase() + &text[first..]
}
