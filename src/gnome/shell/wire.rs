use std::rc::Rc;

use adw::prelude::*;
use trame::desk::Closing;
use trame::files::home_dir;
use trame::input::Command;
use trame::ui::SidebarMode;
use trame::ui::frame::{EditTarget, MenuEntry, SidebarItem};

use crate::gnome::dialogs;
use crate::gnome::sidebar::{RowAction, wire_drag, wire_menu};
use crate::gnome::tabs::watch_outside;
use crate::gnome::tabs::{close_tab, open_editor};
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{commit, refresh, relayout};

pub fn wire(ctx: &Rc<WindowCtx>) {
    wire_rows(ctx);
    wire_actions(ctx);
    wire_add(ctx);
    wire_toggle(ctx);
    wire_files(ctx);
    super::edge::wire_edge(ctx);
    wire_menu(ctx);
    wire_drag(ctx);
    watch_outside(ctx);
    wire_banner(ctx);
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
            show_overlay(&c, shown);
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

fn wire_files(ctx: &Rc<WindowCtx>) {
    let weak = Rc::downgrade(ctx);
    ctx.shell.files_toggle.connect_toggled(move |toggle| {
        let Some(c) = weak.upgrade() else {
            return;
        };
        if c.shell.syncing.get() {
            return;
        }
        let shown = toggle.is_active();
        relayout(&c, |s| s.desk.workspace.file_tree.open = shown);
        if c.shell.split.is_collapsed() {
            show_overlay(&c, shown);
        }
    });
    let weak = Rc::downgrade(ctx);
    ctx.shell.files.on_open(move |path| {
        if let Some(c) = weak.upgrade() {
            open_editor(&c, path);
        }
    });
    for button in [&ctx.shell.files.open, &ctx.shell.files.pick] {
        let weak = Rc::downgrade(ctx);
        button.connect_clicked(move |_| {
            if let Some(c) = weak.upgrade() {
                let start = c.shell.files.root().or_else(home_dir);
                dialogs::choose_folder(&c, start, |s, path| {
                    s.desk.workspace.file_tree.root = Some(path);
                });
            }
        });
    }
}

fn show_overlay(c: &Rc<WindowCtx>, shown: bool) {
    let wanted = shown || c.shell.toggle.is_active() || c.shell.files_toggle.is_active();
    c.shell.split.set_show_sidebar(wanted);
}

fn wire_banner(ctx: &Rc<WindowCtx>) {
    let weak = Rc::downgrade(ctx);
    ctx.shell.notices.banner.connect_button_clicked(move |_| {
        if let Some(c) = weak.upgrade() {
            commit(&c, |s| s.ask_close(Closing::Update));
        }
    });
}
