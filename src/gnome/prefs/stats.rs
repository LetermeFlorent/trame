use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use trame::host::system::{Reader, Stat};
use trame::locale::Strings;

use super::rows::RowSync;

const CHIP_CLASS: &str = "trame-chip";
const CHIP_GAP: i32 = 6;

pub fn chips(rows: &Rc<RowSync>, strings: &Strings) -> gtk::Widget {
    let wrap = adw::WrapBox::builder()
        .child_spacing(CHIP_GAP)
        .line_spacing(CHIP_GAP)
        .build();
    let mut reader = Reader::new(Path::new("/"));
    let words = &strings.stats.words;
    for stat in Stat::ALL
        .into_iter()
        .filter(|stat| reader.can_read(*stat, words))
    {
        wrap.append(&chip(rows, stat, strings.stats.names[stat as usize]));
    }
    wrap.upcast()
}

fn chip(rows: &Rc<RowSync>, stat: Stat, name: &str) -> gtk::ToggleButton {
    let chip = gtk::ToggleButton::with_label(name);
    chip.add_css_class(CHIP_CLASS);
    let writer = Rc::clone(rows);
    chip.connect_toggled(move |chip| {
        let shown = writer.current().map(|p| p.stats.has(stat));
        if shown.is_some_and(|shown| shown != chip.is_active()) {
            writer.write(|p| p.with(|next| next.stats.flip(stat)));
        }
    });
    let shown = chip.clone();
    rows.keep(move |p| shown.set_active(p.stats.has(stat)));
    chip
}
