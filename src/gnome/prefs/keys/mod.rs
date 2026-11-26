mod capture;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use adw::prelude::*;
use trame::display::Platform;
use trame::input::{ACTIONS, Combo, Keymap, Overrides};
use trame::locale::Strings;
use trame::ui::frame::key_label;

use super::rows::RowSync;
use super::{group, icon_button, page};
use crate::gnome::window::WindowCtx;

const GROUPS: [Range<usize>; 6] = [0..4, 4..7, 7..14, 14..16, 16..19, 19..ACTIONS.len()];
const PAGE_NAME: &str = "shortcuts";
const ICON: &str = "preferences-desktop-keyboard-shortcuts-symbolic";

#[derive(Clone, Copy)]
pub struct KeyLabels {
    pub strings: &'static Strings,
    pub platform: Platform,
}

pub fn editable(rows: &Rc<RowSync>, labels: KeyLabels) -> adw::PreferencesPage {
    let mut groups: Vec<adw::PreferencesGroup> = GROUPS
        .map(|range| {
            let list: Vec<gtk::Widget> = range
                .map(|action| command_row(rows, labels, action).upcast())
                .collect();
            group(None, &list)
        })
        .into();
    let strings = labels.strings;
    let reset = adw::ButtonRow::builder()
        .title(strings.keys.all_default)
        .build();
    let writer = Rc::clone(rows);
    reset.connect_activated(move |_| {
        writer.write(|p| p.with(|n| n.shortcuts = Overrides::default()));
    });
    groups.push(group(None, &[reset.upcast()]));
    page(PAGE_NAME, (strings.keys.tab, ICON), &groups)
}

pub fn show(ctx: &Rc<WindowCtx>) {
    let (strings, platform, keymap) = {
        let mut s = ctx.state.borrow_mut();
        (s.desk.strings, s.metrics.platform, s.keymap().clone())
    };
    let groups = GROUPS.map(|range| {
        let list: Vec<gtk::Widget> = range
            .map(|action| {
                let keys = keys_text(&keymap.keys(action), KeyLabels { strings, platform });
                let row = adw::ActionRow::builder()
                    .title(strings.keys.actions[action])
                    .subtitle(keys)
                    .build();
                row.upcast()
            })
            .collect();
        group(None, &list)
    });
    let dialog = adw::PreferencesDialog::builder()
        .title(strings.keys.tab)
        .search_enabled(true)
        .build();
    dialog.add(&page(PAGE_NAME, (strings.keys.tab, ICON), &groups));
    dialog.present(Some(&ctx.window));
}

fn keys_text(keys: &[Combo], KeyLabels { strings, platform }: KeyLabels) -> String {
    if keys.is_empty() {
        return strings.keys.no_key.to_string();
    }
    let labels: Vec<String> = keys
        .iter()
        .map(|c| key_label(c, strings.keys, platform))
        .collect();
    labels.join(", ")
}

fn command_row(rows: &Rc<RowSync>, labels: KeyLabels, action: usize) -> adw::ExpanderRow {
    let row = adw::ExpanderRow::builder()
        .title(labels.strings.keys.actions[action])
        .build();
    let added: RefCell<Vec<gtk::Widget>> = RefCell::default();
    let (expander, later) = (row.clone(), Rc::downgrade(rows));
    rows.keep(move |p| {
        let Some(rows) = later.upgrade() else {
            return;
        };
        added.borrow().iter().for_each(|w| expander.remove(w));
        let keys = Keymap::new(labels.platform, &p.shortcuts).keys(action);
        expander.set_subtitle(&keys_text(&keys, labels));
        let mut made: Vec<gtk::Widget> = keys
            .iter()
            .enumerate()
            .map(|(index, combo)| key_row(&rows, labels, (action, index), combo).upcast())
            .collect();
        made.extend(tools(
            &rows,
            labels,
            action,
            p.shortcuts.keys(action).is_some(),
        ));
        made.iter().for_each(|w| expander.add_row(w));
        *added.borrow_mut() = made;
    });
    row
}

fn key_row(
    rows: &Rc<RowSync>,
    KeyLabels { strings, platform }: KeyLabels,
    (action, index): (usize, usize),
    combo: &Combo,
) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(key_label(combo, strings.keys, platform))
        .use_markup(false)
        .build();
    let remove = icon_button("list-remove-symbolic", strings.remove);
    row.add_suffix(&remove);
    let writer = Rc::clone(rows);
    remove.connect_clicked(move |_| writer.write(|p| capture::without(p, platform, action, index)));
    row
}

fn tools(rows: &Rc<RowSync>, labels: KeyLabels, action: usize, changed: bool) -> [gtk::Widget; 2] {
    let add = adw::ButtonRow::builder()
        .title(labels.strings.keys.add_key)
        .start_icon_name("list-add-symbolic")
        .build();
    let opener = Rc::clone(rows);
    add.connect_activated(move |_| capture::open(&opener, labels.strings, action));
    let reset = adw::ButtonRow::builder()
        .title(labels.strings.keys.default)
        .sensitive(changed)
        .build();
    let writer = Rc::clone(rows);
    reset.connect_activated(move |_| {
        writer.write(|p| p.with(|n| n.shortcuts = n.shortcuts.reset(action)));
    });
    [add.upcast(), reset.upcast()]
}
