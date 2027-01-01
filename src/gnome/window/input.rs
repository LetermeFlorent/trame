use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use super::timer::{refresh, settle_now};
use super::{WindowCtx, pointer};
use crate::gnome::input::clipboard::{copy_active, paste_into_terminal};
use crate::gnome::input::keys::DecodedKey;
use crate::gnome::input::{CaptureOutcome, handle_capture_key, update_modifiers};
use crate::gnome::shell::finder;

pub fn attach(ctx: &Rc<WindowCtx>) {
    attach_keys(ctx);
    pointer::attach_pointer(ctx);
    pointer::attach_scroll(ctx);
    crate::gnome::panes::attach_drop(ctx);
}

fn attach_keys(ctx: &Rc<WindowCtx>) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let pressed = Rc::downgrade(ctx);
    keys.connect_key_pressed(move |_, keyval, keycode, mask| {
        let Some(c) = pressed.upgrade() else {
            return glib::Propagation::Proceed;
        };
        let Some(decoded) = DecodedKey::from_gdk(keyval, keycode, mask) else {
            return glib::Propagation::Proceed;
        };
        if c.window.visible_dialog().is_some() {
            return glib::Propagation::Proceed;
        }
        let exiting = c.exiting();
        let outcome = handle_capture_key(&mut c.state.borrow_mut(), exiting, &decoded);
        handle_outcome(&c, outcome)
    });
    let released = Rc::downgrade(ctx);
    keys.connect_key_released(move |_, _, _, mask| {
        if let Some(c) = released.upgrade() {
            update_modifiers(&mut c.state.borrow_mut(), mask);
            refresh(&c);
        }
    });
    ctx.window.add_controller(keys);
}

pub fn handle_outcome(ctx: &Rc<WindowCtx>, outcome: CaptureOutcome) -> glib::Propagation {
    let display = gtk::prelude::WidgetExt::display(&ctx.window);
    match outcome {
        CaptureOutcome::Pass => glib::Propagation::Proceed,
        CaptureOutcome::Consumed => {
            refresh(ctx);
            settle_now(ctx);
            glib::Propagation::Stop
        }
        CaptureOutcome::ClosePicture => {
            ctx.picture.close();
            glib::Propagation::Stop
        }
        CaptureOutcome::Find => {
            finder::open(ctx);
            glib::Propagation::Stop
        }
        CaptureOutcome::Copy if ctx.shell.finder.edits(&ctx.window, "clipboard.copy") => {
            glib::Propagation::Stop
        }
        CaptureOutcome::Paste if ctx.shell.finder.edits(&ctx.window, "clipboard.paste") => {
            glib::Propagation::Stop
        }
        CaptureOutcome::Copy => {
            copy_active(&mut ctx.state.borrow_mut(), Some(&display));
            refresh(ctx);
            glib::Propagation::Stop
        }
        CaptureOutcome::Paste => {
            let ref_c = Rc::clone(ctx);
            paste_into_terminal(&ctx.state, Some(&display), move || {
                refresh(&ref_c);
                settle_now(&ref_c);
            });
            glib::Propagation::Stop
        }
    }
}

pub fn raise_if_asked(ctx: &Rc<WindowCtx>) {
    let raise = std::mem::take(&mut ctx.state.borrow_mut().raise);
    if raise {
        ctx.window.present();
    }
}
