use std::rc::Rc;

use adw::prelude::*;
use trame::files::home_dir;

use crate::gnome::dialogs;
use crate::gnome::tabs::open_editor;
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::relayout;

pub fn wire(ctx: &Rc<WindowCtx>) {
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
            c.shell.show_overlay(shown);
        }
    });
    let weak = Rc::downgrade(ctx);
    ctx.shell.files.on_open(move |path| {
        if let Some(c) = weak.upgrade() {
            open_editor(&c, path);
        }
    });
    for button in [&ctx.shell.files.open, &ctx.shell.files.pick] {
        wire_pick(ctx, button);
    }
}

fn wire_pick(ctx: &Rc<WindowCtx>, button: &gtk::Button) {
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
