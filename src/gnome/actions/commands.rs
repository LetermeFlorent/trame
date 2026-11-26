use std::rc::Rc;

use adw::prelude::*;
use gtk::gio;
use trame::input::{ACTIONS, Combo, Command, Keymap};

use crate::gnome::input::{accel_of, run_shortcut};
use crate::gnome::window::WindowCtx;
use crate::gnome::window::input::handle_outcome;

const CONTROL_ONLY: [bool; 4] = [true, false, false, false];

pub const NAMES: [&str; ACTIONS.len()] = [
    "new-tab",
    "close-tab",
    "next-tab",
    "previous-tab",
    "new-instance",
    "next-instance",
    "previous-instance",
    "split-right",
    "split-down",
    "focus-left",
    "focus-right",
    "focus-up",
    "focus-down",
    "toggle-sidebar",
    "copy",
    "paste",
    "font-bigger",
    "font-smaller",
    "font-reset",
    "scroll-page-up",
    "scroll-page-down",
    "scroll-top",
    "scroll-bottom",
];

pub fn install_commands(ctx: &Rc<WindowCtx>) {
    for (name, command) in NAMES.into_iter().zip(ACTIONS) {
        let action = gio::SimpleAction::new(name, None);
        let weak = Rc::downgrade(ctx);
        action.connect_activate(move |_, _| {
            if let Some(c) = weak.upgrade() {
                run(&c, command);
            }
        });
        ctx.window.add_action(&action);
    }
    ctx.window.connect_visible_dialog_notify(|window| {
        set_enabled(window, window.visible_dialog().is_none())
    });
    bind_accels(ctx);
}

fn set_enabled(window: &adw::ApplicationWindow, enabled: bool) {
    for name in NAMES {
        let action = window.lookup_action(name);
        if let Some(simple) = action.and_downcast::<gio::SimpleAction>() {
            simple.set_enabled(enabled);
        }
    }
}

fn run(ctx: &Rc<WindowCtx>, command: Command) {
    let exiting = ctx.fleet.upgrade().is_some_and(|f| f.borrow().exiting);
    let outcome = {
        let mut s = ctx.state.borrow_mut();
        if s.picture_open {
            return;
        }
        run_shortcut(&mut s, exiting, command)
    };
    handle_outcome(ctx, outcome);
}

pub fn bind_accels(ctx: &WindowCtx) {
    let Some(app) = ctx.window.application() else {
        return;
    };
    let keymap = ctx.state.borrow_mut().keymap().clone();
    for (name, combos) in accel_table(&keymap) {
        let accels: Vec<String> = combos
            .iter()
            .filter_map(accel_of)
            .map(|(key, mods)| gtk::accelerator_name(key, mods).to_string())
            .collect();
        let refs: Vec<&str> = accels.iter().map(String::as_str).collect();
        app.set_accels_for_action(&format!("win.{name}"), &refs);
    }
}

pub fn accel_table(keymap: &Keymap) -> Vec<(&'static str, Vec<Combo>)> {
    NAMES
        .into_iter()
        .zip(ACTIONS)
        .enumerate()
        .map(|(index, (name, command))| {
            let mut combos = keymap.keys(index);
            if command == Command::Copy {
                combos.retain(|c| c.chord.flags() != CONTROL_ONLY);
            }
            (name, combos)
        })
        .collect()
}
