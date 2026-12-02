use std::rc::Rc;

use adw::prelude::*;
use trame::locale::Strings;
use trame::preferences::SshHost;

use crate::gnome::prefs::icon_button;

pub type OnHost = Rc<dyn Fn(SshHost)>;

pub struct OnSaved {
    pub pick: Option<OnHost>,
    pub edit: OnHost,
    pub forget: OnHost,
}

pub fn fill_saved(list: &gtk::ListBox, hosts: &[SshHost], strings: &Strings, on: &OnSaved) {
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
            .activatable(on.pick.is_some())
            .build();
        let change = icon_button("document-edit-symbolic", strings.change);
        let remove = icon_button("user-trash-symbolic", strings.remove);
        row.add_suffix(&change);
        row.add_suffix(&remove);
        if let Some(pick) = on.pick.clone() {
            let picked = host.clone();
            row.connect_activated(move |_| pick(picked.clone()));
        }
        let (edit, edited) = (Rc::clone(&on.edit), host.clone());
        change.connect_clicked(move |_| edit(edited.clone()));
        let (forget, forgot) = (Rc::clone(&on.forget), host.clone());
        remove.connect_clicked(move |_| forget(forgot.clone()));
        list.append(&row);
    }
}
