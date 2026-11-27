use std::rc::Rc;

use adw::prelude::*;
use trame::desk::Closing;
use trame::input::Command;
use trame::ui::SidebarMode;
use trame::ui::frame::{EditTarget, MenuEntry, SidebarItem};

use crate::gnome::dialogs;
use crate::gnome::sidebar::{RowAction, wire_drag, wire_menu};
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{commit, relayout};

pub fn wire(ctx: &Rc<WindowCtx>) {
    wire_rows(ctx);
    wire_actions(ctx);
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
        match c.shell.sidebar.item_at(row) {
            Some(SidebarItem::Instance(id)) => relayout(&c, |s| s.desk.activate_instance(id)),
            Some(SidebarItem::Tab(id)) => relayout(&c, |s| s.desk.workspace.activate_tab(id)),
            None => {}
        }
    });
}

fn wire_actions(ctx: &Rc<WindowCtx>) {
    let weak = Rc::downgrade(ctx);
    ctx.shell.sidebar.on_action(move |action| {
        let Some(c) = weak.upgrade() else {
            return;
        };
        let exiting = c.exiting();
        match action {
            RowAction::Fold(id) => commit(&c, |s| s.desk.workspace.toggle_folded(id)),
            RowAction::Close(SidebarItem::Instance(id)) => {
                commit(&c, |s| s.ask_close(Closing::Instance(id)));
            }
            RowAction::Close(SidebarItem::Tab(id)) => commit(&c, |s| {
                let effects = s.desk.close_tab(exiting, id);
                s.apply(effects);
            }),
            RowAction::Rename(item) => {
                let target = match item {
                    SidebarItem::Instance(id) => EditTarget::Instance(id),
                    SidebarItem::Tab(id) => EditTarget::Tab(id),
                };
                dialogs::open(&c, target, MenuEntry::Rename);
            }
        }
    });
}

fn wire_add(ctx: &Rc<WindowCtx>) {
    let added = Rc::downgrade(ctx);
    ctx.shell.sidebar.add.connect_clicked(move |_| {
        if let Some(c) = added.upgrade() {
            let exiting = c.exiting();
            commit(&c, |s| s.run_command(exiting, Command::NewInstance));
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
        relayout(&c, |s| s.desk.workspace.sidebar = mode);
    });
}

fn wire_banner(ctx: &Rc<WindowCtx>) {
    let restart = Rc::downgrade(ctx);
    ctx.shell.notices.banner.connect_button_clicked(move |_| {
        if let Some(c) = restart.upgrade() {
            commit(&c, |s| s.ask_close(Closing::Update));
        }
    });
}
