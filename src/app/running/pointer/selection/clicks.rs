use std::time::Instant;

use trame::term::SelectionKind;

use super::{Cell, Selecting};
use crate::app::running::pointer::MULTI_CLICK;

pub(super) const CLICK_KINDS: [SelectionKind; 3] = [
    SelectionKind::Simple,
    SelectionKind::Word,
    SelectionKind::Line,
];

impl Selecting {
    pub(in crate::app::running) fn count_click(&mut self, cell: Cell) -> usize {
        let now = Instant::now();
        let count = match self.clicks {
            Some((at, last, count)) if last == cell && now - at < MULTI_CLICK => {
                count % CLICK_KINDS.len() + 1
            }
            _ => 1,
        };
        self.clicks = Some((now, cell, count));
        count
    }
}
