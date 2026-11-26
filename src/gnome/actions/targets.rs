use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use trame::desk::Closing;
use trame::input::Command;
use trame::ui::frame::{EditTarget, MenuEntry};
use trame::workspace::{InstanceId, PaneId};

use crate::gnome::dialogs;
use crate::gnome::state::WindowState;
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{refresh, settle_now};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Edit(MenuEntry),
    Run(Command),
    Close,
}

pub const INSTANCE_ACTS: [(&str, Act); 6] = [
    ("instance-rename", Act::Edit(MenuEntry::Rename)),
    ("instance-color", Act::Edit(MenuEntry::Color)),
    ("instance-icon", Act::Edit(MenuEntry::Icon)),
    ("instance-folder", Act::Edit(MenuEntry::Folder)),
    ("instance-ssh", Act::Edit(MenuEntry::Ssh)),
    ("instance-close", Act::Close),
];

pub const TAB_ACTS: [(&str, Act); 7] = [
    ("tab-rename", Act::Edit(MenuEntry::Rename)),
    ("tab-color", Act::Edit(MenuEntry::Color)),
    ("tab-folder", Act::Edit(MenuEntry::Folder)),
    ("tab-ssh", Act::Edit(MenuEntry::Ssh)),
    ("tab-split-right", Act::Run(Command::SplitRight)),
    ("tab-split-down", Act::Run(Command::SplitDown)),
    ("tab-close", Act::Close),
];

pub const PANE_ACTS: [(&str, Act); 3] = [
    ("pane-new-tab", Act::Run(Command::NewTab)),
    ("pane-new-ssh", Act::Edit(MenuEntry::Ssh)),
    ("pane-split-right", Act::Run(Command::SplitRight)),
];

pub fn install_window(ctx: &Rc<WindowCtx>) {
    let number = Some(glib::VariantTy::UINT32);
    for (name, act) in INSTANCE_ACTS {
        add_action(ctx, name, number, move |c, id| {
            if let Some(id) = id {
                dispatch(c, EditTarget::Instance(InstanceId(id)), act);
            }
        });
    }
    for (name, act) in PANE_ACTS {
        add_action(ctx, name, number, move |c, pane| {
            if let Some(pane) = pane {
                on_pane(c, PaneId(pane), act);
            }
        });
    }
    for (name, act) in TAB_ACTS {
        add_action(ctx, name, None, move |c, _| {
            if let Some(id) = c.menu_tab.get() {
                dispatch(c, EditTarget::Tab(id), act);
            }
        });
    }
}

fn add_action(
    ctx: &Rc<WindowCtx>,
    name: &str,
    ty: Option<&glib::VariantTy>,
    run: impl Fn(&Rc<WindowCtx>, Option<u32>) + 'static,
) {
    let action = gio::SimpleAction::new(name, ty);
    let weak = Rc::downgrade(ctx);
    action.connect_activate(move |_, value| {
        if let Some(c) = weak.upgrade() {
            run(&c, value.and_then(u32::from_variant));
        }
    });
    ctx.window.add_action(&action);
}

fn on_pane(ctx: &Rc<WindowCtx>, pane: PaneId, act: Act) {
    let tab = {
        let mut s = ctx.state.borrow_mut();
        s.desk.focus_pane(pane);
        s.desk.workspace.active_tab()
    };
    if let Some(tab) = tab {
        dispatch(ctx, EditTarget::Tab(tab), act);
    }
}

fn dispatch(ctx: &Rc<WindowCtx>, target: EditTarget, act: Act) {
    let exiting = ctx.exiting();
    let shown = run_on(&mut ctx.state.borrow_mut(), exiting, target, act);
    refresh(ctx);
    settle_now(ctx);
    if let Some(entry) = shown {
        dialogs::open(ctx, target, entry);
    }
}

pub fn run_on(
    state: &mut WindowState,
    exiting: bool,
    target: EditTarget,
    act: Act,
) -> Option<MenuEntry> {
    match target {
        EditTarget::Instance(id) => {
            state.desk.workspace.instance_index(id)?;
            state.desk.activate_instance(id);
        }
        EditTarget::Tab(id) => {
            state.desk.workspace.locate(id)?;
            state.desk.workspace.activate_tab(id);
        }
    }
    state.relayout();
    match (act, target) {
        (Act::Edit(entry), _) => return Some(entry),
        (Act::Run(command), _) => state.run_command(exiting, command),
        (Act::Close, EditTarget::Instance(id)) => state.ask_close(Closing::Instance(id)),
        (Act::Close, EditTarget::Tab(id)) => {
            let effects = state.desk.close_tab(exiting, id);
            state.apply(effects);
        }
    }
    None
}
