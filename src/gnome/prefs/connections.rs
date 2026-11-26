use std::rc::{Rc, Weak};

use adw::prelude::*;
use trame::locale::Strings;
use trame::ui::frame::SettingControl;

use super::hosts::{OnHost, fill_saved, form_of, host_fields, row_of};
use super::rows::{RowSync, switch};
use super::{group, page as preferences_page};

pub fn page(rows: &Rc<RowSync>, strings: &'static Strings) -> adw::PreferencesPage {
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .build();
    list.add_css_class("boxed-list");
    let (shown, later) = (list.clone(), Rc::downgrade(rows));
    rows.keep(move |_| {
        let Some(ctx) = later.upgrade().and_then(|r| r.ctx.upgrade()) else {
            return;
        };
        let hosts = ctx.state.borrow().desk.known_hosts();
        fill_saved(&shown, &hosts, strings, (None, forgetter(&later)));
    });
    let fields = host_fields(strings);
    let add = adw::ButtonRow::builder().title(strings.add).build();
    add.connect_activated(adder(rows, fields.clone()));
    let mut form: Vec<gtk::Widget> = fields.iter().map(|row| row.clone().upcast()).collect();
    form.push(add.upcast());
    let keep = SettingControl::KeepRemoteTasks;
    let tasks = [switch(rows, strings.keep_remote_tasks, keep, |p| {
        [p.keep_remote_tasks, true]
    })
    .upcast()];
    let groups = [
        group(Some(strings.servers), &[list.upcast()]),
        group(Some(strings.new_connection), &form),
        group(None, &tasks),
    ];
    preferences_page(
        "connections",
        (strings.connections_tab, "network-server-symbolic"),
        &groups,
    )
}

fn forgetter(rows: &Weak<RowSync>) -> OnHost {
    let rows = rows.clone();
    Rc::new(move |host| {
        let Some(rows) = rows.upgrade() else {
            return;
        };
        let Some(ctx) = rows.ctx.upgrade() else {
            return;
        };
        ctx.state.borrow_mut().forget(host);
        rows.settle(&ctx);
    })
}

fn adder(rows: &Rc<RowSync>, fields: [adw::EntryRow; 4]) -> impl Fn(&adw::ButtonRow) + 'static {
    let rows = Rc::downgrade(rows);
    move |_| {
        let Some(rows) = rows.upgrade() else {
            return;
        };
        let Some(ctx) = rows.ctx.upgrade() else {
            return;
        };
        let texts = fields.each_ref().map(|row| row.text());
        let mut entry = form_of(texts.each_ref().map(|t| t.as_str()));
        let stored = ctx.state.borrow_mut().store_host(&mut entry);
        if stored.is_none() {
            if let Some(row) = row_of(&fields, entry.form.focus()) {
                row.add_css_class("error");
                row.grab_focus();
            }
            return;
        }
        fields.iter().for_each(|row| row.set_text(""));
        rows.settle(&ctx);
    }
}
