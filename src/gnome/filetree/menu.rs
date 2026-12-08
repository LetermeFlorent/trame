use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::{gdk, gio, glib};

use super::listing::entry_of;
use crate::gnome::dialogs;
use crate::gnome::window::WindowCtx;

const NEW_FILE: &str = "tree-new-file";
const NEW_FOLDER: &str = "tree-new-folder";

type Place = Rc<RefCell<Option<PathBuf>>>;

pub fn wire_menu(ctx: &Rc<WindowCtx>) {
    let place = Place::default();
    for (name, dir) in [(NEW_FILE, false), (NEW_FOLDER, true)] {
        let action = gio::SimpleAction::new(name, None);
        let (weak, place) = (Rc::downgrade(ctx), place.clone());
        action.connect_activate(move |_, _| {
            let picked = place.borrow().clone();
            if let (Some(c), Some(folder)) = (weak.upgrade(), picked) {
                dialogs::new_file(&c, folder, dir);
            }
        });
        ctx.window.add_action(&action);
    }
    let click = gtk::GestureClick::builder()
        .button(gdk::BUTTON_SECONDARY)
        .build();
    let weak = Rc::downgrade(ctx);
    click.connect_pressed(move |gesture, _, x, y| {
        gesture.set_state(gtk::EventSequenceState::Claimed);
        open_at(&weak, &place, x, y);
    });
    ctx.shell.files.list.add_controller(click);
}

fn open_at(ctx: &Weak<WindowCtx>, place: &Place, x: f64, y: f64) {
    let Some(c) = ctx.upgrade() else {
        return;
    };
    let Some(root) = c.shell.files.root() else {
        return;
    };
    let list = &c.shell.files.list;
    place.replace(Some(folder_at(list, x, y).unwrap_or(root)));
    let strings = c.state.borrow().desk.strings;
    let section = gio::Menu::new();
    for (label, name) in [
        (strings.new_file, NEW_FILE),
        (strings.new_folder, NEW_FOLDER),
    ] {
        let item = gio::MenuItem::new(Some(label), None);
        item.set_action_and_target_value(Some(&format!("win.{name}")), None);
        section.append_item(&item);
    }
    let model = gio::Menu::new();
    model.append_section(None, &section);
    let menu = gtk::PopoverMenu::from_model(Some(&model));
    menu.add_css_class("trame-tree-menu");
    menu.set_has_arrow(false);
    menu.set_halign(gtk::Align::Start);
    menu.set_parent(&c.shell.split);
    menu.connect_closed(|menu| {
        let menu = menu.clone();
        glib::idle_add_local_once(move || menu.unparent());
    });
    let clicked = gtk::graphene::Point::new(x as f32, y as f32);
    let origin = list
        .compute_point(&c.shell.split, &clicked)
        .unwrap_or(clicked);
    let point = gdk::Rectangle::new(origin.x() as i32, origin.y() as i32, 1, 1);
    menu.set_pointing_to(Some(&point));
    menu.popup();
}

fn folder_at(list: &gtk::ListView, x: f64, y: f64) -> Option<PathBuf> {
    let mut widget = list.pick(x, y, gtk::PickFlags::DEFAULT);
    while let Some(current) = widget {
        if let Some(expander) = current.downcast_ref::<gtk::TreeExpander>() {
            let entry = expander.item().as_ref().and_then(entry_of)?;
            return match entry.folder {
                true => Some(entry.path),
                false => entry.path.parent().map(Path::to_path_buf),
            };
        }
        widget = current.parent();
    }
    None
}
