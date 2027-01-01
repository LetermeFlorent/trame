use std::rc::Rc;

use adw::prelude::*;
use trame::desk::Closing;
use trame::input::Command;
use trame::ui::SidebarMode;
use trame::ui::frame::{EditTarget, MenuEntry, SidebarItem};

use crate::gnome::dialogs;
use crate::gnome::sidebar::stats::wire_stats;
use crate::gnome::sidebar::{RowAction, wire_drag, wire_menu};
use crate::gnome::tabs::{close_tab, watch_outside};
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{commit, refresh, relayout};

pub fn wire(ctx: &Rc<WindowCtx>) {
    wire_rows(ctx);
    wire_actions(ctx);
    wire_add(ctx);
    wire_toggle(ctx);
    super::edge::wire_edge(ctx);
    wire_menu(ctx);
    wire_drag(ctx);
    wire_stats(ctx);
    watch_outside(ctx);
    wire_notices(ctx);
    super::finder::wire(ctx);
}

fn wire_rows(ctx: &Rc<WindowCtx>) {
    let weak = Rc::downgrade(ctx);
    ctx.shell.sidebar.list.connect_row_selected(move |_, row| {
        let (Some(c), Some(row)) = (weak.upgrade(), row) else {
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
        if let Some(c) = weak.upgrade() {
            on_row_action(&c, action);
        }
    });
}

fn on_row_action(c: &Rc<WindowCtx>, action: RowAction) {
    match action {
        RowAction::Fold(id) => commit(c, |s| s.desk.workspace.toggle_folded(id)),
        RowAction::Close(SidebarItem::Instance(id)) => {
            commit(c, |s| s.ask_close(Closing::Instance(id)));
        }
        RowAction::Close(SidebarItem::Tab(id)) => close_tab(c, id),
        RowAction::Rename(item) => {
            let target = match item {
                SidebarItem::Instance(id) => EditTarget::Instance(id),
                SidebarItem::Tab(id) => EditTarget::Tab(id),
            };
            dialogs::open(c, target, MenuEntry::Rename);
        }
    }
}

fn wire_add(ctx: &Rc<WindowCtx>) {
    let weak = Rc::downgrade(ctx);
    ctx.shell.sidebar.add.connect_clicked(move |_| {
        if let Some(c) = weak.upgrade() {
            let exiting = c.exiting();
            commit(&c, |s| s.run_command(exiting, Command::NewInstance));
        }
    });
}

fn wire_toggle(ctx: &Rc<WindowCtx>) {
    let weak = Rc::downgrade(ctx);
    ctx.shell.toggle.connect_toggled(move |toggle| {
        let Some(c) = weak.upgrade() else {
            return;
        };
        if c.shell.syncing.get() {
            return;
        }
        let shown = toggle.is_active();
        let collapsed = c.shell.split.is_collapsed();
        relayout(&c, |s| {
            let ws = &mut s.desk.workspace;
            ws.sidebar = match (shown, collapsed) {
                (true, _) if ws.sidebar == SidebarMode::Rail => SidebarMode::Rail,
                (true, _) => SidebarMode::Open,
                (false, true) => ws.sidebar,
                (false, false) => SidebarMode::Hidden,
            };
        });
        if collapsed {
            c.shell.show_overlay(shown);
        }
    });
    let weak = Rc::downgrade(ctx);
    ctx.shell.split.connect_show_sidebar_notify(move |split| {
        if let Some(c) = weak.upgrade().filter(|_| split.is_collapsed()) {
            refresh(&c);
        }
    });
    let weak = Rc::downgrade(ctx);
    ctx.shell.split.connect_collapsed_notify(move |_| {
        if let Some(c) = weak.upgrade() {
            refresh(&c);
        }
    });
}

fn wire_notices(ctx: &Rc<WindowCtx>) {
    for notice in [&ctx.shell.sidebar.notice, &ctx.shell.notices.spare] {
        let weak = Rc::downgrade(ctx);
        notice.button.connect_clicked(move |_| {
            if let Some(c) = weak.upgrade() {
                commit(&c, |s| s.ask_close(Closing::Update));
            }
        });
    }
}
