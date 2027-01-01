use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use trame::desk::Desk;
use trame::input::Command;
use trame::locale::Strings;
use trame::term::Step;

use super::header::command_label;
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::refresh;

const GAP: i32 = 6;
const WIDTH: i32 = 560;
const LONGEST_WORD: i32 = 120;
const COUNT_CHARS: i32 = 12;
const OLDER_ICON: &str = "go-up-symbolic";
const NEWER_ICON: &str = "go-down-symbolic";
const CLOSE_ICON: &str = "window-close-symbolic";
const WRONG: &str = "error";

pub struct FindBar {
    pub bar: gtk::SearchBar,
    entry: gtk::SearchEntry,
    count: gtk::Label,
    older: gtk::Button,
    newer: gtk::Button,
    close: gtk::Button,
}

impl FindBar {
    pub(super) fn new() -> Self {
        let button = |icon| {
            let button = gtk::Button::from_icon_name(icon);
            button.set_valign(gtk::Align::Center);
            button
        };
        let entry = gtk::SearchEntry::builder()
            .hexpand(true)
            .search_delay(0)
            .build();
        if let Some(text) = entry.delegate().and_downcast::<gtk::Text>() {
            text.set_max_length(LONGEST_WORD);
        }
        let count = gtk::Label::builder().width_chars(COUNT_CHARS).build();
        count.add_css_class("dim-label");
        count.add_css_class("numeric");
        let (older, newer) = (button(OLDER_ICON), button(NEWER_ICON));
        let close = button(CLOSE_ICON);
        close.add_css_class("flat");
        let steps = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        steps.add_css_class("linked");
        steps.append(&older);
        steps.append(&newer);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, GAP);
        line.append(&entry);
        line.append(&count);
        line.append(&steps);
        line.append(&close);
        let clamp = adw::Clamp::builder()
            .maximum_size(WIDTH)
            .child(&line)
            .build();
        let bar = gtk::SearchBar::builder().child(&clamp).build();
        Self {
            bar,
            entry,
            count,
            older,
            newer,
            close,
        }
    }

    pub(super) fn label(&self, strings: &Strings) {
        let name = command_label(strings, Command::Find).unwrap_or_default();
        self.entry.set_placeholder_text(Some(name));
        self.entry
            .update_property(&[gtk::accessible::Property::Label(name)]);
        for (button, text) in [
            (&self.older, strings.result_above),
            (&self.newer, strings.result_below),
            (&self.close, strings.close),
        ] {
            button.set_tooltip_text(Some(text));
            button.update_property(&[gtk::accessible::Property::Label(text)]);
        }
    }

    pub(super) fn sync(&self, desk: &Desk) {
        let open = desk.finder.is_open();
        if self.bar.is_search_mode() != open {
            self.bar.set_search_mode(open);
        }
        if !open {
            return;
        }
        let found = desk.search_found();
        let count = desk.search_count();
        match !count.is_empty() && !found {
            true => self.entry.add_css_class(WRONG),
            false => self.entry.remove_css_class(WRONG),
        }
        self.count.set_text(&count);
        self.older.set_sensitive(found);
        self.newer.set_sensitive(found);
    }

    pub fn edits(&self, window: &adw::ApplicationWindow, action: &str) -> bool {
        let focus = GtkWindowExt::focus(window);
        let text = focus.filter(|focus| focus.is_ancestor(&self.entry));
        text.is_some_and(|text| text.activate_action(action, None).is_ok())
    }
}

pub fn open(ctx: &Rc<WindowCtx>) {
    ctx.state.borrow_mut().desk.open_search();
    refresh(ctx);
    let entry = &ctx.shell.finder.entry;
    entry.grab_focus();
    entry.select_region(0, -1);
}

fn close(ctx: &Rc<WindowCtx>) {
    ctx.state.borrow_mut().desk.close_search();
    ctx.panes.borrow_mut().take_focus_back();
    refresh(ctx);
}

fn step(ctx: &Rc<WindowCtx>, step: Step) {
    let mut state = ctx.state.borrow_mut();
    state.desk.step_search(step);
    if let Some(id) = state.desk.workspace.active_tab() {
        state.motion.stop_scroll(id);
    }
    drop(state);
    refresh(ctx);
}

pub(super) fn wire(ctx: &Rc<WindowCtx>) {
    let finder = &ctx.shell.finder;
    let on = |run: fn(&Rc<WindowCtx>)| {
        let weak = Rc::downgrade(ctx);
        move || {
            if let Some(ctx) = weak.upgrade() {
                run(&ctx);
            }
        }
    };
    let (older, newer) = (on(|c| step(c, Step::Older)), on(|c| step(c, Step::Newer)));
    finder.older.connect_clicked(move |_| older());
    finder.newer.connect_clicked(move |_| newer());
    let (crossed, escaped) = (on(close), on(close));
    finder.close.connect_clicked(move |_| crossed());
    finder.entry.connect_stop_search(move |_| escaped());
    let typed = on(|ctx| {
        let text = ctx.shell.finder.entry.text();
        ctx.state.borrow_mut().desk.search(&text);
        refresh(ctx);
    });
    finder.entry.connect_changed(move |_| typed());
    wire_keys(ctx, &finder.entry);
}

fn wire_keys(ctx: &Rc<WindowCtx>, entry: &gtk::SearchEntry) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = Rc::downgrade(ctx);
    keys.connect_key_pressed(move |_, key, _, held| {
        let (Some(ctx), Some(towards)) = (weak.upgrade(), direction(key, held)) else {
            return glib::Propagation::Proceed;
        };
        step(&ctx, towards);
        glib::Propagation::Stop
    });
    entry.add_controller(keys);
}

pub(super) fn direction(key: gdk::Key, held: gdk::ModifierType) -> Option<Step> {
    let shift = held.contains(gdk::ModifierType::SHIFT_MASK);
    match key {
        gdk::Key::Return | gdk::Key::KP_Enter if shift => Some(Step::Newer),
        gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::Up => Some(Step::Older),
        gdk::Key::Down => Some(Step::Newer),
        _ => None,
    }
}
