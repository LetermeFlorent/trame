use std::rc::{Rc, Weak};

use adw::prelude::*;
use trame::locale::Strings;
use trame::ui::frame::SettingControl;

use super::hosts::{HostFields, OnHost, OnSaved, fill_saved, host_fields};
use super::rows::{RowSync, switch};
use super::{group, page as preferences_page};
use crate::gnome::dialogs::heading;

pub fn page(rows: &Rc<RowSync>, strings: &'static Strings) -> adw::PreferencesPage {
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .build();
    list.add_css_class("boxed-list");
    let fields = host_fields(strings);
    let add = adw::ButtonRow::builder().title(strings.add).build();
    let (shown, later) = (list.clone(), Rc::downgrade(rows));
    let editor = fields.clone();
    rows.keep(move |_| {
        let Some(ctx) = later.upgrade().and_then(|r| r.ctx.upgrade()) else {
            return;
        };
        let hosts = ctx.state.borrow().desk.known_hosts();
        let edited = editor.clone();
        let on = OnSaved {
            pick: None,
            edit: Rc::new(move |host| edited.edit(host)),
            forget: forgetter(&later, &editor),
        };
        fill_saved(&shown, &hosts, strings, &on);
    });
    add.connect_activated(adder(rows, fields.clone()));
    let mut form = fields.widgets();
    form.push(add.clone().upcast());
    let new_connection = group(Some(strings.new_connection), &form);
    retitle_on_mode(&fields, &add, &new_connection, strings);
    let tasks = [keep_tasks(rows, strings)];
    let groups = [
        group(Some(strings.servers), &[list.upcast()]),
        new_connection,
        group(None, &tasks),
    ];
    preferences_page(
        "connections",
        (strings.connections_tab, "network-server-symbolic"),
        &groups,
    )
}

fn keep_tasks(rows: &Rc<RowSync>, strings: &'static Strings) -> gtk::Widget {
    let keep = SettingControl::KeepRemoteTasks;
    switch(rows, strings.keep_remote_tasks, keep, |p| {
        [p.keep_remote_tasks, true]
    })
    .upcast()
}

fn retitle_on_mode(
    fields: &HostFields,
    add: &adw::ButtonRow,
    new_connection: &adw::PreferencesGroup,
    strings: &'static Strings,
) {
    let (button, titled) = (add.downgrade(), new_connection.downgrade());
    fields.on_mode(move |editing| {
        let (label, title) = match editing {
            true => (strings.save, strings.change),
            false => (strings.add, strings.new_connection),
        };
        if let (Some(button), Some(titled)) = (button.upgrade(), titled.upgrade()) {
            button.set_title(label);
            titled.set_title(&heading(title));
        }
    });
}

fn forgetter(rows: &Weak<RowSync>, fields: &HostFields) -> OnHost {
    let (rows, fields) = (rows.clone(), fields.clone());
    Rc::new(move |host| {
        fields.forgotten(&host);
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

fn adder(rows: &Rc<RowSync>, fields: HostFields) -> impl Fn(&adw::ButtonRow) + 'static {
    let rows = Rc::downgrade(rows);
    move |_| {
        let Some(rows) = rows.upgrade() else {
            return;
        };
        let Some(ctx) = rows.ctx.upgrade() else {
            return;
        };
        if fields.store(&ctx).is_none() {
            return;
        }
        rows.settle(&ctx);
    }
}
