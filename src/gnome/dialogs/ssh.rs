use std::rc::{Rc, Weak};

use adw::prelude::*;
use trame::desk::Edit;
use trame::preferences::SshHost;
use trame::ui::frame::EditTarget;

use super::{commit, sheet};
use crate::gnome::prefs::group;
use crate::gnome::prefs::hosts::{OnHost, fill_saved, host_fields, store_fields};
use crate::gnome::window::WindowCtx;

struct SshDialog {
    ctx: Weak<WindowCtx>,
    dialog: adw::Dialog,
    list: gtk::ListBox,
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
    let form: Vec<gtk::Widget> = fields.iter().map(|row| row.clone().upcast()).collect();
    let connect = adw::ButtonRow::builder().title(strings.connect).build();
    connect.add_css_class("suggested-action");
    page.add(&group(Some(strings.servers), &[list.clone().upcast()]));
    page.add(&group(Some(strings.new_connection), &form));
    page.add(&group(None, &[connect.clone().upcast()]));
    let dialog = sheet(strings.ssh_connection, &page);
    let saved = Rc::new(SshDialog {
        ctx: Rc::downgrade(ctx),
        dialog: dialog.clone(),
        list,
        target,
    });
    fill(&saved);
    let later = Rc::downgrade(&saved);
    super::confirm::on_return(ctx, &dialog, move || {
        if let Some(saved) = later.upgrade() {
            fill(&saved);
        }
    });
    let submit = Rc::new(submitter(&saved, fields.clone()));
    let run = Rc::clone(&submit);
    connect.connect_activated(move |_| run());
    for row in &fields {
        let run = Rc::clone(&submit);
        row.connect_entry_activated(move |_| run());
    }
    dialog.present(Some(&ctx.window));
}

fn fill(saved: &Rc<SshDialog>) {
    let Some(ctx) = saved.ctx.upgrade() else {
        return;
    };
    let (strings, hosts) = {
        let state = ctx.state.borrow();
        (state.desk.strings, state.desk.known_hosts())
    };
    let (picker, forgetter) = (Rc::downgrade(saved), Rc::downgrade(saved));
    let pick: OnHost = Rc::new(move |host| {
        if let Some(saved) = picker.upgrade() {
            connect_to(&saved, host);
        }
    });
    let forget: OnHost = Rc::new(move |host| {
        if let Some(saved) = forgetter.upgrade() {
            forget_host(&saved, host);
        }
    });
    fill_saved(&saved.list, &hosts, strings, (Some(pick), forget));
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
    commit(&ctx, |s| s.forget(host));
    fill(saved);
}

fn submitter(saved: &Rc<SshDialog>, rows: [adw::EntryRow; 4]) -> impl Fn() + 'static {
    let saved = Rc::downgrade(saved);
    move || {
        let Some(saved) = saved.upgrade() else {
            return;
        };
        let Some(ctx) = saved.ctx.upgrade() else {
            return;
        };
        if let Some(host) = store_fields(&ctx, &rows) {
            connect_to(&saved, host);
        }
    }
}
