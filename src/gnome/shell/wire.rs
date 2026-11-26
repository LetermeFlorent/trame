use std::rc::Rc;

use adw::prelude::*;
use trame::desk::Closing;
use trame::input::Command;
use trame::ui::SidebarMode;

use crate::gnome::sidebar::{wire_drag, wire_menu};
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{refresh, settle_now};

pub fn wire(ctx: &Rc<WindowCtx>) {
    wire_rows(ctx);
    wire_add(ctx);
    wire_toggle(ctx);
    wire_menu(ctx);
    wire_drag(ctx);
    wire_banner(ctx);
}

fn wire_rows(ctx: &Rc<WindowCtx>) {
    let picked = Rc::downgrade(ctx);
    ctx.shell.sidebar.list.connect_row_selected(move |_, row| {
        let (Some(c), Some(row)) = (picked.upgrade(), row) else {
            return;
        };
        if c.shell.syncing.get() {
            return;
        }
        let Some(id) = c.shell.sidebar.instance_at(row) else {
            return;
        };
        let mut s = c.state.borrow_mut();
        s.desk.activate_instance(id);
        s.relayout();
        drop(s);
        refresh(&c);
    });
}

fn wire_add(ctx: &Rc<WindowCtx>) {
    let added = Rc::downgrade(ctx);
    ctx.shell.sidebar.add.connect_clicked(move |_| {
        if let Some(c) = added.upgrade() {
            let exiting = c.fleet.upgrade().is_some_and(|f| f.borrow().exiting);
            c.state
                .borrow_mut()
                .run_command(exiting, Command::NewInstance);
            refresh(&c);
            settle_now(&c);
        }
    });
}

fn wire_toggle(ctx: &Rc<WindowCtx>) {
    let shown = Rc::downgrade(ctx);
    ctx.shell.split.connect_show_sidebar_notify(move |split| {
        let Some(c) = shown.upgrade() else {
            return;
        };
        if c.shell.syncing.get() || split.is_collapsed() {
            return;
        }
        let mode = match split.shows_sidebar() {
            true => SidebarMode::Open,
            false => SidebarMode::Rail,
        };
        let mut s = c.state.borrow_mut();
        s.desk.workspace.sidebar = mode;
        s.relayout();
        drop(s);
        refresh(&c);
    });
}

fn wire_banner(ctx: &Rc<WindowCtx>) {
    let restart = Rc::downgrade(ctx);
    ctx.shell.notices.banner.connect_button_clicked(move |_| {
        if let Some(c) = restart.upgrade() {
            c.state.borrow_mut().ask_close(Closing::Update);
            refresh(&c);
            settle_now(&c);
        }
    });
}
