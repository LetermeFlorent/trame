use std::rc::Rc;

use adw::prelude::*;
use trame::locale::Strings;
use trame::preferences::Preferences;
use trame::workspace::Numbering;

use super::rows::{Rows, toggle};
use super::{group, page as preferences_page};

pub(super) type Flag = fn(&mut Numbering) -> &mut bool;

pub fn page(rows: &Rc<Rows>, strings: &Strings) -> adw::PreferencesPage {
    let flags: [(&str, Flag); 3] = [
        (strings.numbered_instances, |n| &mut n.shown),
        (strings.renumber_on_close, |n| &mut n.on_close),
        (strings.renumber_on_move, |n| &mut n.on_move),
    ];
    let list: Vec<gtk::Widget> = flags
        .into_iter()
        .enumerate()
        .map(|(index, (label, flag))| {
            let first = index == 0;
            let read = move |p: &Preferences| numbering_state(p, flag, first);
            let flip = move |p: &Preferences| p.with(|n| *flag(&mut n.numbering) ^= true);
            toggle(rows, label, read, flip).upcast()
        })
        .collect();
    let groups = [group(None, &list)];
    preferences_page(
        "instances",
        (strings.instances_section, "view-grid-symbolic"),
        &groups,
    )
}

pub(super) fn numbering_state(p: &Preferences, flag: Flag, first: bool) -> [bool; 2] {
    let mut numbering = p.numbering;
    [*flag(&mut numbering), first || numbering.shown]
}
