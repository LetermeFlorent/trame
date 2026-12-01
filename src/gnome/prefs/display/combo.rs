use std::rc::Rc;

use adw::prelude::*;

use crate::gnome::prefs::rows::{Read, RowSync, Write};

pub(super) fn chosen<T: Copy>(all: &[T], index: u32, current: T) -> T {
    all.get(index as usize).copied().unwrap_or(current)
}

pub(super) fn position<T: PartialEq>(all: &[T], current: &T) -> u32 {
    all.iter().position(|c| c == current).unwrap_or_default() as u32
}

pub(super) fn combo(
    rows: &Rc<RowSync>,
    title: &str,
    labels: &[&str],
    (read, write): (Read<u32>, Write<u32>),
) -> adw::ComboRow {
    let row = adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(labels))
        .build();
    let writer = Rc::clone(rows);
    row.connect_selected_notify(move |row| {
        let chosen = row.selected();
        if writer.current().is_some_and(|p| read(&p) != chosen) {
            writer.write(|p| write(p, chosen));
        }
    });
    let shown = row.clone();
    rows.keep(move |p| shown.set_selected(read(p)));
    row
}
