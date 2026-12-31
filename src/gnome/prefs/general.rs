pub(super) mod terminals;

use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use gtk::accessible::Property::Description;
use gtk::glib;
use trame::desk::FolderTarget;
use trame::files::{home_dir, short_path};
use trame::locale::Strings;
use trame::preferences::{Preferences, Recall};
use trame::ui::frame::SettingControl;

use super::rows::{RowSync, live_rows, switch};
use super::{group, icon_button, page};
use crate::gnome::dialogs::choose_folder;

pub fn general(rows: &Rc<RowSync>, strings: &'static Strings) -> adw::PreferencesPage {
    let launch = Recall::ALL.map(|recall| {
        let label = match recall {
            Recall::Instances => strings.remember_instances,
            Recall::Tabs => strings.remember_tabs,
            Recall::Text => strings.restore_text,
        };
        let read = move |p: &Preferences| [p.recalls(recall), p.can_recall(recall)];
        switch(rows, label, SettingControl::Recall(recall), read).upcast()
    });
    let notify = switch(
        rows,
        strings.notify_waiting,
        SettingControl::NotifyWaiting,
        |p| [p.notify_waiting, true],
    );
    let others = [folder_row(rows, strings).upcast(), notify.upcast()];
    let [terminals, questions] = terminals::terminals(rows, strings);
    let groups = [
        group(Some(strings.at_launch), &launch),
        group(None, &others),
        terminals,
        questions,
    ];
    page(
        "general",
        (strings.general, "preferences-system-symbolic"),
        &groups,
    )
}

fn folder_row(rows: &Rc<RowSync>, strings: &'static Strings) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(strings.default_folder))
        .build();
    let choose = icon_button("folder-open-symbolic", strings.choose);
    let clear = icon_button("edit-clear-symbolic", strings.remove);
    row.add_suffix(&choose);
    row.add_suffix(&clear);
    let picker = Rc::clone(rows);
    choose.connect_clicked(move |_| pick_folder(&picker));
    let writer = Rc::clone(rows);
    clear.connect_clicked(move |_| writer.write(|p| p.with(|n| n.default_folder = None)));
    let (shown, cleared, later) = (row.clone(), clear.clone(), Rc::downgrade(rows));
    rows.keep(move |p| {
        let ctx = live_rows(&later).map(|(_, ctx)| ctx);
        let current = ctx.and_then(|c| c.state.borrow().desk.active_folder());
        let folder = p.default_folder.as_deref();
        let hint = folder_hint(folder, current.as_deref());
        let suggested = hint.as_ref().is_some_and(|(_, suggested)| *suggested);
        let hint = hint.map(|(text, _)| {
            let text = glib::markup_escape_text(&text);
            match suggested {
                true => format!("<span alpha=\"60%\"><i>{text}</i></span>"),
                false => text.to_string(),
            }
        });
        shown.set_subtitle(&hint.unwrap_or_default());
        match suggested {
            true => shown.update_property(&[Description(strings.suggested_folder)]),
            false => shown.reset_property(gtk::AccessibleProperty::Description),
        }
        cleared.set_sensitive(folder.is_some());
    });
    row
}

pub(super) fn folder_hint(chosen: Option<&Path>, current: Option<&Path>) -> Option<(String, bool)> {
    let shown = chosen.or(current)?;
    Some((short_path(shown, home_dir().as_deref()), chosen.is_none()))
}

fn pick_folder(rows: &Rc<RowSync>) {
    let Some(ctx) = rows.ctx.upgrade() else {
        return;
    };
    let start = ctx.state.borrow().desk.preferences.default_folder.clone();
    let later = Rc::downgrade(rows);
    choose_folder(&ctx, start, move |s, path| {
        s.folder_picked(FolderTarget::Default, path);
        glib::idle_add_local_once(move || {
            if let Some(rows) = later.upgrade() {
                rows.sync();
            }
        });
    });
}
