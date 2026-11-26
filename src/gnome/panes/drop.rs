use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio};

use super::session_at;
use crate::gnome::input::drop_scroll::apply_file_drop;
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::refresh;

pub fn attach_drop(ctx: &Rc<WindowCtx>) {
    let drop_target = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    let weak = Rc::downgrade(ctx);
    drop_target.connect_drop(move |_, val, x, y| {
        let Some(c) = weak
            .upgrade()
            .filter(|c| c.window.visible_dialog().is_none())
        else {
            return false;
        };
        let Ok(list) = val.get::<gdk::FileList>() else {
            return false;
        };
        let files: Vec<_> = list
            .files()
            .into_iter()
            .filter_map(|f: gio::File| f.path())
            .collect();
        let refs: Vec<&Path> = files.iter().map(Path::new).collect();
        let mut s = c.state.borrow_mut();
        let tab = session_at(c.stack.upcast_ref(), x, y).map(|(id, ..)| id);
        let inst = s.desk.workspace.active_instance();
        let pane = tab.and_then(|id| inst?.find(id));
        let ok = apply_file_drop(&mut s, pane, &refs);
        drop(s);
        if ok {
            refresh(&c);
        }
        ok
    });
    ctx.stack.add_controller(drop_target);
}
