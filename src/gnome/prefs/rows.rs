use std::cell::RefCell;
use std::ptr;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::glib;
use trame::preferences::Preferences;
use trame::ui::frame::SettingControl;

use crate::gnome::actions::bind_accels;
use crate::gnome::state::prefs::preference_for;
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{refresh, settle_now};

type RowUpdate = Box<dyn Fn(&Preferences)>;
pub type Read<T> = fn(&Preferences) -> T;
pub type Write<T> = fn(&Preferences, T) -> Preferences;
pub type Flag<'a> = (&'a str, SettingControl, fn(&Preferences) -> [bool; 2]);

pub fn live_rows(rows: &Weak<RowSync>) -> Option<(Rc<RowSync>, Rc<WindowCtx>)> {
    let rows = rows.upgrade()?;
    let ctx = rows.ctx.upgrade()?;
    Some((rows, ctx))
}

pub struct RowSync {
    pub ctx: Weak<WindowCtx>,
    pub dialog: glib::WeakRef<adw::PreferencesDialog>,
    updates: RefCell<Vec<RowUpdate>>,
}

impl RowSync {
    pub fn new(ctx: &Rc<WindowCtx>, dialog: &adw::PreferencesDialog) -> Rc<Self> {
        Rc::new(Self {
            ctx: Rc::downgrade(ctx),
            dialog: dialog.downgrade(),
            updates: RefCell::new(Vec::new()),
        })
    }

    pub fn current(&self) -> Option<Preferences> {
        let ctx = self.ctx.upgrade()?;
        Some(ctx.state.borrow().desk.preferences.clone())
    }

    pub fn write(&self, next: impl FnOnce(&Preferences) -> Preferences) {
        let Some(ctx) = self.ctx.upgrade() else {
            return;
        };
        let relabeled = {
            let mut s = ctx.state.borrow_mut();
            let before = s.desk.strings;
            let wanted = next(&s.desk.preferences);
            s.set_preferences(wanted);
            !ptr::eq(before, s.desk.strings)
        };
        push(&ctx);
        match (relabeled, self.dialog.upgrade()) {
            (true, Some(dialog)) => super::reopen(&ctx, &dialog),
            _ => self.sync(),
        }
    }

    pub fn settle(&self, ctx: &Rc<WindowCtx>) {
        push(ctx);
        self.sync();
    }

    pub fn sync(&self) {
        if let Some(prefs) = self.current() {
            self.updates.borrow().iter().for_each(|sync| sync(&prefs));
        }
    }

    pub fn keep(&self, sync: impl Fn(&Preferences) + 'static) {
        self.updates.borrow_mut().push(Box::new(sync));
    }

    pub fn clear(&self) {
        self.updates.borrow_mut().clear();
    }
}

fn push(ctx: &Rc<WindowCtx>) {
    super::density::apply(ctx.state.borrow().desk.preferences.density);
    refresh(ctx);
    settle_now(ctx);
    bind_accels(ctx);
}

pub fn switch(
    rows: &Rc<RowSync>,
    title: &str,
    control: SettingControl,
    read: impl Fn(&Preferences) -> [bool; 2] + 'static,
) -> adw::SwitchRow {
    toggle(rows, title, read, move |p| preference_for(p, control))
}

pub fn toggle(
    rows: &Rc<RowSync>,
    title: &str,
    read: impl Fn(&Preferences) -> [bool; 2] + 'static,
    flip: impl Fn(&Preferences) -> Preferences + 'static,
) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder().title(title).build();
    let (read, writer) = (Rc::new(read), Rc::clone(rows));
    let reader = Rc::clone(&read);
    row.connect_active_notify(move |row| {
        if writer
            .current()
            .is_some_and(|p| reader(&p)[0] != row.is_active())
        {
            writer.write(&flip);
        }
    });
    let shown = row.clone();
    rows.keep(move |p| {
        let [on, enabled] = read(p);
        shown.set_active(on);
        shown.set_sensitive(enabled);
    });
    row
}

pub fn spin(
    rows: &Rc<RowSync>,
    title: &str,
    (min, max, step): (f64, f64, f64),
    (read, write): (Read<f64>, Write<f64>),
) -> adw::SpinRow {
    let row = adw::SpinRow::with_range(min, max, step);
    row.set_title(title);
    let writer = Rc::clone(rows);
    row.connect_value_notify(move |row| {
        let value = row.value();
        if writer.current().is_some_and(|p| read(&p) != value) {
            writer.write(|p| write(p, value));
        }
    });
    let shown = row.clone();
    rows.keep(move |p| shown.set_value(read(p)));
    row
}
