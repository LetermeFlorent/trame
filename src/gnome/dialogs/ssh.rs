use std::cell::RefCell;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use trame::desk::Edit;
use trame::locale::Strings;
use trame::preferences::SshHost;
use trame::ui::frame::EditTarget;

use super::{commit, sheet};
use crate::gnome::prefs::group;
use crate::gnome::prefs::hosts::{HostFields, OnHost, OnSaved, fill_saved, host_fields};
use crate::gnome::window::WindowCtx;

struct SshDialog {
    ctx: Weak<WindowCtx>,
    dialog: adw::Dialog,
    list: gtk::ListBox,
    fields: HostFields,
    target: EditTarget,
}

pub fn open(ctx: &Rc<WindowCtx>, target: EditTarget) {
    let strings = ctx.state.borrow().desk.strings;
    let page = adw::PreferencesPage::new();
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    let fields = host_fields(strings);
    let form = fields.widgets();
    let connect = adw::ButtonRow::builder().title(strings.connect).build();
    connect.add_css_class("suggested-action");
    page.add(&group(Some(strings.servers), &[list.clone().upcast()]));
    let new_connection = group(Some(strings.new_connection), &form);
    page.add(&new_connection);
    retitle_on_mode(&fields, &new_connection, strings);
    page.add(&group(None, &[connect.clone().upcast()]));
    let dialog = sheet(strings.ssh_connection, &page);
    let saved = Rc::new(SshDialog {
        ctx: Rc::downgrade(ctx),
        dialog: dialog.clone(),
        list,
        fields: fields.clone(),
        target,
    });
    fill(&saved);
    let later = Rc::downgrade(&saved);
    super::on_return(ctx, &dialog, move || {
        if let Some(saved) = later.upgrade() {
            fill(&saved);
        }
    });
    let submit = Rc::new(submitter(&saved));
    let run = Rc::clone(&submit);
    connect.connect_activated(move |_| run());
    for row in fields.rows() {
        let run = Rc::clone(&submit);
        row.connect_entry_activated(move |_| run());
    }
    keep_until_closed(ctx, &dialog, &saved);
    dialog.present(Some(&ctx.window));
}

fn retitle_on_mode(
    fields: &HostFields,
    new_connection: &adw::PreferencesGroup,
    strings: &'static Strings,
) {
    let titled = new_connection.downgrade();
    fields.on_mode(move |editing| {
        let title = match editing {
            true => strings.change,
            false => strings.new_connection,
        };
        if let Some(titled) = titled.upgrade() {
            titled.set_title(&super::heading(title));
        }
    });
}

fn keep_until_closed(ctx: &Rc<WindowCtx>, dialog: &adw::Dialog, saved: &Rc<SshDialog>) {
    let kept = Rc::new(RefCell::new(Some(Rc::clone(saved))));
    let dropped = Rc::clone(&kept);
    let on_destroy = ctx.window.connect_destroy(move |_| drop(dropped.take()));
    let (window, handler) = (ctx.window.downgrade(), RefCell::new(Some(on_destroy)));
    dialog.connect_closed(move |_| {
        drop(kept.take());
        if let (Some(window), Some(id)) = (window.upgrade(), handler.take()) {
            window.disconnect(id);
        }
    });
}

fn fill(saved: &Rc<SshDialog>) {
    let Some(ctx) = saved.ctx.upgrade() else {
        return;
    };
    let (strings, hosts) = {
        let state = ctx.state.borrow();
        (state.desk.strings, state.desk.known_hosts())
    };
    let on = OnSaved {
        pick: Some(on_host(saved, |saved, host| connect_to(saved, host))),
        edit: on_host(saved, |saved, host| saved.fields.edit(host)),
        forget: on_host(saved, forget_host),
    };
    fill_saved(&saved.list, &hosts, strings, &on);
}

fn on_host(saved: &Rc<SshDialog>, run: fn(&Rc<SshDialog>, SshHost)) -> OnHost {
    let saved = Rc::downgrade(saved);
    Rc::new(move |host| {
        if let Some(saved) = saved.upgrade() {
            run(&saved, host);
        }
    })
}

fn connect_to(saved: &SshDialog, host: SshHost) {
    let Some(ctx) = saved.ctx.upgrade() else {
        return;
    };
    saved.dialog.close();
    let target = saved.target;
    commit(&ctx, |s| {
        let effects = s.desk.commit(target, Edit::Host(host));
        s.apply(effects);
    });
}

fn forget_host(saved: &Rc<SshDialog>, host: SshHost) {
    let Some(ctx) = saved.ctx.upgrade() else {
        return;
    };
    saved.fields.forgotten(&host);
    commit(&ctx, |s| s.forget(host));
    fill(saved);
}

fn submitter(saved: &Rc<SshDialog>) -> impl Fn() + 'static {
    let saved = Rc::downgrade(saved);
    move || {
        let Some(saved) = saved.upgrade() else {
            return;
        };
        let Some(ctx) = saved.ctx.upgrade() else {
            return;
        };
        if let Some(host) = saved.fields.store(&ctx) {
            connect_to(&saved, host);
        }
    }
}
