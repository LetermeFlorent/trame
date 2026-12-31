use adw::prelude::*;

use super::Sidebar;
use super::row::Row;

pub const RAIL_WIDTH: f64 = 44.0;

impl Sidebar {
    pub fn set_rail(&self, rail: bool) {
        if self.rail.replace(rail) == rail {
            return;
        }
        self.notice.shrink(rail);
        self.header.set_show_title(!rail);
        self.header.set_show_start_title_buttons(!rail);
        self.header.set_show_end_title_buttons(!rail);
        for row in self.rows.borrow().iter() {
            row.compact(rail);
        }
    }
}

impl Row {
    pub(super) fn compact(&self, rail: bool) {
        let row = match self {
            Self::Tab(row) => return row.widget.set_visible(!rail),
            Self::Instance(row) => row,
        };
        row.rail.set(rail);
        row.show_front();
        row.name.set_visible(!rail);
        row.ends.set_visible(!rail);
        let tip = rail.then(|| row.name.text());
        row.widget.set_tooltip_text(tip.as_deref());
        if let Some(line) = row.widget.child() {
            line.set_halign(match rail {
                true => gtk::Align::Center,
                false => gtk::Align::Fill,
            });
        }
    }
}
