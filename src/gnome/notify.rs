use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use adw::prelude::*;
use gtk::gio::{BusType, DBusCallFlags, DBusConnection, DBusSignalFlags, SignalSubscription};
use gtk::glib::{self, Variant, VariantTy};
use gtk::{gdk, gio};
use trame::desk::Alert;
use trame::session::SessionId;

use super::APP_ID;
use super::input::clipboard::write_text;
use super::state::WindowState;
use super::window::WindowCtx;

const SERVER: &str = "org.freedesktop.Notifications";
const SERVER_PATH: &str = "/org/freedesktop/Notifications";
const APP_NAME: &str = "Trame";
const ICON: &str = "trame";
const CLICKED: &str = "default";
const SERVER_TIMEOUT: i32 = -1;

#[derive(Default)]
pub struct Popups {
    server: OnceCell<(DBusConnection, SignalSubscription)>,
    shown: RefCell<HashMap<u32, String>>,
    token: RefCell<Option<String>>,
}

impl Popups {
    fn on_screen(&self, tab: &str) -> u32 {
        let shown = self.shown.borrow();
        let same = shown.iter().find(|(_, other)| *other == tab);
        same.map_or(0, |(id, _)| *id)
    }

    fn close(&self, id: u32) {
        if let Some((bus, _)) = self.server.get() {
            let id = (id,).to_variant();
            bus.call(
                Some(SERVER),
                SERVER_PATH,
                SERVER,
                "CloseNotification",
                Some(&id),
                None,
                DBusCallFlags::NONE,
                SERVER_TIMEOUT,
                gio::Cancellable::NONE,
                |_| {},
            );
        }
    }

    fn close_all(&self) {
        let shown = std::mem::take(&mut *self.shown.borrow_mut());
        shown.into_keys().for_each(|id| self.close(id));
    }
}

impl Drop for Popups {
    fn drop(&mut self) {
        self.close_all();
    }
}

pub fn forward(ctx: &Rc<WindowCtx>, id: SessionId) {
    let mut state = ctx.state.borrow_mut();
    copy_for_program(&state, id, &gtk::prelude::WidgetExt::display(&ctx.window));
    let seen = state.focused && state.frame.panes.iter().any(|p| p.active == Some(id));
    let alert = state.desk.take_alert(id, seen, Instant::now());
    drop(state);
    if let Some(alert) = alert {
        let weak = Rc::downgrade(ctx);
        glib::spawn_future_local(async move {
            if let Some(ctx) = weak.upgrade()
                && show(&ctx, &alert).await.is_err()
            {
                ask_for_attention(&ctx.window);
            }
        });
    }
}

pub fn seen(ctx: &WindowCtx) {
    ctx.state.borrow_mut().desk.alerts_seen();
    ctx.popups.close_all();
}

fn copy_for_program(state: &WindowState, id: SessionId, display: &gdk::Display) {
    let desk = &state.desk;
    let session = desk.sessions.get(id);
    let text = session.and_then(|session| session.terminal().screen_mut().take_clipboard());
    let active = state.focused && desk.workspace.active_tab() == Some(id);
    if let Some(text) = text.filter(|_| active && desk.preferences.program_clipboard) {
        write_text(&text, Some(display));
    }
}

async fn show(ctx: &Rc<WindowCtx>, alert: &Alert) -> Result<(), glib::Error> {
    if ctx.popups.server.get().is_none() {
        let bus = gio::bus_get_future(BusType::Session).await?;
        let answers = listen(ctx, &bus);
        let _ = ctx.popups.server.set((bus, answers));
    }
    let Some((bus, _)) = ctx.popups.server.get() else {
        return Ok(());
    };
    let request = request(alert, ctx.popups.on_screen(&alert.tab));
    let away = !ctx.state.borrow().focused;
    let reply = bus
        .call_future(
            Some(SERVER),
            SERVER_PATH,
            SERVER,
            "Notify",
            Some(&request),
            Some(VariantTy::new("(u)").expect("a valid type")),
            DBusCallFlags::NONE,
            SERVER_TIMEOUT,
        )
        .await?;
    if let Some((id,)) = reply.get::<(u32,)>() {
        if away && ctx.state.borrow().focused {
            ctx.popups.close(id);
        } else {
            let tab = alert.tab.clone();
            ctx.popups.shown.borrow_mut().insert(id, tab);
        }
    }
    Ok(())
}

fn request(alert: &Alert, replaces: u32) -> Variant {
    let hints = glib::VariantDict::new(None);
    hints.insert("desktop-entry", APP_ID);
    let body = glib::markup_escape_text(&alert.body);
    (
        APP_NAME,
        replaces,
        ICON,
        alert.title.as_str(),
        body.as_str(),
        vec![CLICKED, ""],
        hints,
        SERVER_TIMEOUT,
    )
        .to_variant()
}

fn listen(ctx: &Rc<WindowCtx>, bus: &DBusConnection) -> SignalSubscription {
    let weak = Rc::downgrade(ctx);
    bus.subscribe_to_signal(
        Some(SERVER),
        Some(SERVER),
        None,
        Some(SERVER_PATH),
        None,
        DBusSignalFlags::NONE,
        move |signal| {
            if let Some(ctx) = weak.upgrade() {
                answered(&ctx, signal.signal_name, signal.parameters);
            }
        },
    )
}

fn answered(ctx: &WindowCtx, signal: &str, values: &Variant) {
    let popups = &ctx.popups;
    let Some(id) = values.try_child_value(0).and_then(|id| id.get::<u32>()) else {
        return;
    };
    let Some(tab) = popups.shown.borrow().get(&id).cloned() else {
        return;
    };
    match signal {
        "ActivationToken" => {
            let token = values.try_child_value(1).and_then(|token| token.get());
            popups.token.replace(token);
        }
        "ActionInvoked" => {
            let token = popups.token.take();
            if let Some(fleet) = ctx.fleet.upgrade() {
                fleet.borrow().show_tab(&tab, token.as_deref());
            }
        }
        "NotificationClosed" => {
            popups.shown.borrow_mut().remove(&id);
        }
        _ => {}
    }
}

fn ask_for_attention(window: &adw::ApplicationWindow) {
    if let Some(surface) = window.surface().and_downcast::<gdk::Toplevel>() {
        surface.focus(gdk::CURRENT_TIME);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_clickable_and_its_text_cannot_carry_markup() {
        let alert = Alert {
            tab: "1-2-3".to_owned(),
            title: "Fix the menu".to_owned(),
            body: "<b>Delete</b> & go?".to_owned(),
        };
        let request = request(&alert, 7);
        assert_eq!(request.type_().as_str(), "(susssasa{sv}i)");
        assert_eq!(request.child_get::<u32>(1), 7);
        assert_eq!(request.child_get::<String>(3), alert.title);
        let body: String = request.child_get(4);
        assert_eq!(body, "&lt;b&gt;Delete&lt;/b&gt; &amp; go?");
        assert_eq!(request.child_get::<Vec<String>>(5), [CLICKED, ""]);
    }
}
