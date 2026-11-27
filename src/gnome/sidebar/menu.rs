use std::cell::Cell;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::{gdk, glib};
use trame::ui::frame::SidebarItem;

use crate::gnome::actions::{instance_menu, tab_menu};
use crate::gnome::window::WindowCtx;

const MENU_KEYS: &str = "Menu|<Shift>F10";

pub fn wire_menu(ctx: &Rc<WindowCtx>) {
    let list = &ctx.shell.sidebar.list;
    let click = gtk::GestureClick::builder()
        .button(gdk::BUTTON_SECONDARY)
        .build();
    let weak = Rc::downgrade(ctx);
    click.connect_pressed(move |gesture, _, x, y| {
        gesture.set_state(gtk::EventSequenceState::Claimed);
        open_at(&weak, x, y);
    });
    list.add_controller(click);
    wire_long_press(ctx, list);
    let weak = Rc::downgrade(ctx);
    let action = gtk::CallbackAction::new(move |list, _| {
        let row = list.focus_child().and_downcast::<gtk::ListBoxRow>();
        let bounds = row.and_then(|row| row.compute_bounds(list));
        if let Some(b) = bounds {
            open_at(&weak, f64::from(b.x() + b.width() / 2.0), f64::from(b.y()));
        }
        glib::Propagation::Stop
    });
    let keys = gtk::ShortcutController::new();
    keys.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string(MENU_KEYS),
        Some(action),
    ));
    list.add_controller(keys);
}

fn wire_long_press(ctx: &Rc<WindowCtx>, list: &gtk::ListBox) {
    let on_button = Rc::new(Cell::new(false));
    let probe = gtk::GestureClick::new();
    probe.set_propagation_phase(gtk::PropagationPhase::Capture);
    let flag = on_button.clone();
    let weak_list = list.downgrade();
    probe.connect_pressed(move |_, _, x, y| {
        if let Some(list) = weak_list.upgrade() {
            flag.set(over_button(&list, x, y));
        }
    });
    list.add_controller(probe);
    let press = gtk::GestureLongPress::new();
    let weak = Rc::downgrade(ctx);
    press.connect_pressed(move |_, x, y| {
        if !on_button.get() {
            open_at(&weak, x, y);
        }
    });
    list.add_controller(press);
}

fn over_button(list: &gtk::ListBox, x: f64, y: f64) -> bool {
    let picked = list.pick(x, y, gtk::PickFlags::DEFAULT);
    picked.is_some_and(|w| w.ancestor(gtk::Button::static_type()).is_some())
}

fn open_at(ctx: &Weak<WindowCtx>, x: f64, y: f64) {
    let Some(c) = ctx.upgrade() else {
        return;
    };
    let row = c.shell.sidebar.list.row_at_y(y as i32);
    let Some(item) = row.and_then(|row| c.shell.sidebar.item_at(&row)) else {
        return;
    };
    let strings = c.state.borrow().desk.strings;
    let model = match item {
        SidebarItem::Instance(id) => instance_menu(strings, id),
        SidebarItem::Tab(id) => {
            c.menu_tab.set(Some(id));
            tab_menu(strings)
        }
    };
    let menu = gtk::PopoverMenu::from_model(Some(&model));
    menu.set_has_arrow(false);
    menu.set_halign(gtk::Align::Start);
    menu.set_parent(&c.shell.split);
    menu.connect_closed(|menu| {
        let menu = menu.clone();
        glib::idle_add_local_once(move || menu.unparent());
    });
    let clicked = gtk::graphene::Point::new(x as f32, y as f32);
    let origin = (c.shell.sidebar.list)
        .compute_point(&c.shell.split, &clicked)
        .unwrap_or(clicked);
    let point = gdk::Rectangle::new(origin.x() as i32, origin.y() as i32, 1, 1);
    menu.set_pointing_to(Some(&point));
    menu.popup();
}
