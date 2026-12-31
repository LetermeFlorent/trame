use std::cell::{Cell, RefCell};

use adw::prelude::*;

const NOTICE_CLASS: &str = "trame-notice";
const LINE_CLASS: &str = "trame-notice-line";
const GAP: i32 = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct News {
    pub icon: &'static str,
    pub text: String,
    pub answers: bool,
}

pub struct Notice {
    pub button: gtk::Button,
    line: gtk::Box,
    icon: gtk::Image,
    text: gtk::Label,
    small: Cell<bool>,
    news: RefCell<Option<News>>,
}

impl Notice {
    pub fn line() -> Self {
        let notice = Self::new();
        notice.button.add_css_class(LINE_CLASS);
        notice
    }

    pub fn icon() -> Self {
        let notice = Self::new();
        notice.button.set_valign(gtk::Align::Center);
        notice.shrink(true);
        notice
    }

    fn new() -> Self {
        let icon = gtk::Image::new();
        let text = gtk::Label::builder().wrap(true).xalign(0.0).build();
        text.add_css_class("numeric");
        let line = gtk::Box::new(gtk::Orientation::Horizontal, GAP);
        line.append(&icon);
        line.append(&text);
        let button = gtk::Button::builder().child(&line).visible(false).build();
        button.add_css_class("flat");
        button.add_css_class(NOTICE_CLASS);
        Self {
            button,
            line,
            icon,
            text,
            small: Cell::new(false),
            news: RefCell::new(None),
        }
    }

    pub fn shrink(&self, small: bool) {
        self.small.set(small);
        self.text.set_visible(!small);
        self.line.set_halign(match small {
            true => gtk::Align::Center,
            false => gtk::Align::Fill,
        });
        self.explain();
    }

    pub fn show(&self, news: Option<&News>) {
        if self.news.borrow().as_ref() == news {
            return;
        }
        self.news.replace(news.cloned());
        self.button.set_visible(news.is_some());
        if let Some(news) = news {
            self.icon.set_icon_name(Some(news.icon));
            self.text.set_text(&news.text);
            self.button.set_sensitive(news.answers);
            self.explain();
        }
    }

    fn explain(&self) {
        let news = self.news.borrow();
        let tip = news.as_ref().filter(|_| self.small.get());
        self.button.set_tooltip_text(tip.map(|n| n.text.as_str()));
    }
}
