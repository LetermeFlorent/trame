use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use trame::desk::Closing;
use trame::input::Command;
use trame::ui::SidebarMode;
use trame::ui::frame::{EditTarget, MenuEntry, SidebarItem, dragged_width};

use crate::gnome::dialogs;
use crate::gnome::sidebar::{RowAction, wire_drag, wire_menu};
use crate::gnome::state::WindowState;
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{commit, refresh, relayout};

pub fn wire(ctx: &Rc<WindowCtx>) {
    wire_rows(ctx);
    wire_actions(ctx);
    wire_add(ctx);
    wire_toggle(ctx);
    wire_edge(ctx);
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
            false => SidebarMode::Hidden,
        };
        relayout(&c, |s| s.desk.workspace.sidebar = mode);
    });
    let folded = Rc::downgrade(ctx);
    ctx.shell.split.connect_collapsed_notify(move |_| {
        if let Some(c) = folded.upgrade() {
            refresh(&c);
        }
    });
}

fn wire_edge(ctx: &Rc<WindowCtx>) {
    let drag = gtk::GestureDrag::new();
    let grab = Rc::new(Cell::new((0.0, None)));
    let (begun, held) = (Rc::downgrade(ctx), grab.clone());
    drag.connect_drag_begin(move |gesture, _, _| {
        let Some(c) = begun.upgrade() else {
            return;
        };
        let shown = c.shell.sidebar.view.width() as f32;
        let start = c.state.borrow().desk.workspace.sidebar_width;
        let offset = pointer_width(&c, gesture).map_or(0.0, |at| shown - at);
        held.set((offset, start));
    });
    let (moved, held) = (Rc::downgrade(ctx), grab.clone());
    drag.connect_drag_update(move |gesture, _, _| {
        let Some(c) = moved.upgrade() else {
            return;
        };
        if let Some(at) = pointer_width(&c, gesture) {
            let (offset, start) = held.get();
            relayout(&c, |s| resize(s, at + offset, start));
        }
    });
    let ended = Rc::downgrade(ctx);
    drag.connect_drag_end(move |gesture, dx, _| {
        let Some(c) = ended.upgrade() else {
            return;
        };
        let at = pointer_width(&c, gesture).filter(|_| dx != 0.0);
        commit(&c, |s| {
            if let Some(at) = at {
                let (offset, start) = grab.get();
                resize(s, at + offset, start);
            }
        });
    });
    ctx.shell.edge.add_controller(drag);
}

fn pointer_width(ctx: &WindowCtx, gesture: &gtk::GestureDrag) -> Option<f32> {
    let split = &ctx.shell.split;
    let (x, y) = gesture.point(None)?;
    let at = gtk::graphene::Point::new(x as f32, y as f32);
    let at = ctx.shell.edge.compute_point(split, &at)?;
    Some(match split.sidebar_position() {
        gtk::PackType::Start => at.x(),
        _ => split.width() as f32 - at.x(),
    })
}

pub(super) fn resize(s: &mut WindowState, width: f32, start: Option<f32>) {
    let ws = &mut s.desk.workspace;
    let width = dragged_width(width);
    ws.sidebar_width = width.or(start);
    ws.sidebar = match width {
        Some(_) => SidebarMode::Open,
        None => SidebarMode::Rail,
    };
}

fn wire_banner(ctx: &Rc<WindowCtx>) {
    let restart = Rc::downgrade(ctx);
    ctx.shell.notices.banner.connect_button_clicked(move |_| {
        if let Some(c) = restart.upgrade() {
            commit(&c, |s| s.ask_close(Closing::Update));
        }
    });
}
