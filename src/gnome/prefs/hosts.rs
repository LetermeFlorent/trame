use std::rc::Rc;

use adw::prelude::*;
use trame::desk::HostForm;
use trame::input::TextField;
use trame::locale::Strings;
use trame::preferences::{FormField, SshHost};

use super::icon_button;

pub type OnHost = Rc<dyn Fn(SshHost)>;

pub fn fill_saved(
    list: &gtk::ListBox,
    hosts: &[SshHost],
    strings: &Strings,
    (pick, forget): (Option<OnHost>, OnHost),
) {
    list.remove_all();
    if hosts.is_empty() {
        let empty = adw::ActionRow::builder()
            .title(strings.no_connections)
            .build();
        list.append(&empty);
    }
    for host in hosts {
        let row = adw::ActionRow::builder()
            .title(host.label())
            .use_markup(false)
            .activatable(pick.is_some())
            .build();
        let button = icon_button("user-trash-symbolic", strings.remove);
        row.add_suffix(&button);
        let (picked, forgot) = (host.clone(), host.clone());
        if let Some(pick) = pick.clone() {
            row.connect_activated(move |_| pick(picked.clone()));
        }
        let forget = Rc::clone(&forget);
        button.connect_clicked(move |_| forget(forgot.clone()));
        list.append(&row);
    }
}

pub fn host_fields(strings: &Strings) -> [adw::EntryRow; 4] {
    let entry = |title: &str| adw::EntryRow::builder().title(title).build();
    let secret = adw::PasswordEntryRow::builder()
        .title(strings.ssh_password)
        .build();
    let rows = [
        entry(strings.ssh_address),
        entry(strings.ssh_user),
        entry(strings.ssh_port),
        secret.upcast(),
    ];
    for row in &rows {
        row.connect_changed(|row| row.remove_css_class("error"));
    }
    rows
}

pub fn form_of(texts: [&str; 4]) -> HostForm {
    let mut entry = HostForm::new();
    for (field, text) in FormField::ALL.into_iter().zip(texts) {
        entry.form.focus_on(field);
        *entry.form.focused_mut() = TextField::new(text);
    }
    entry
}

pub fn row_of(rows: &[adw::EntryRow; 4], field: FormField) -> Option<&adw::EntryRow> {
    let index = FormField::ALL.iter().position(|f| *f == field)?;
    rows.get(index)
}
