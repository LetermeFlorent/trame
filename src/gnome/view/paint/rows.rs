use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::mem;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{graphene, gsk};
use trame::term::grid::Grid;
use trame::term::{Highlights, Screen};
use trame::theme::Theme;
use trame::ui::terminal::CursorPlace;
use trame::ui::terminal::links::LinkSpan;

use super::strips::RowCells;
use super::text::{draw_row, row_links};
use super::{Paint, bg};
use crate::gnome::view::TermView;
use crate::gnome::view::metrics::Metrics;

const SELECTED: u8 = 1;

#[derive(PartialEq)]
pub struct Look {
    theme: Theme,
    metrics: Metrics,
    bold_is_bright: bool,
    serial: u32,
}

impl Look {
    pub fn new(view: &TermView, theme: &Theme, metrics: &Metrics, bold_is_bright: bool) -> Self {
        Self {
            theme: theme.clone(),
            metrics: metrics.clone(),
            bold_is_bright,
            serial: view.pango_context().serial(),
        }
    }
}

#[derive(Clone, Default)]
pub struct Drawn {
    pub under: Option<gsk::RenderNode>,
    pub over: Option<gsk::RenderNode>,
}

#[derive(Default)]
pub struct RowCache {
    look: Option<Look>,
    known: HashMap<u64, Drawn>,
}

impl RowCache {
    pub fn begin(&mut self, look: Look) {
        if self.look.as_ref() != Some(&look) {
            self.known.clear();
            self.look = Some(look);
        }
    }

    fn frame(&mut self, keys: &[u64], mut draw: impl FnMut(usize) -> Drawn) -> Vec<Drawn> {
        let mut last = mem::take(&mut self.known);
        let rows = keys.iter().enumerate().map(|(index, key)| {
            let kept = self.known.get(key).cloned().or_else(|| last.remove(key));
            let row = kept.unwrap_or_else(|| draw(index));
            self.known.insert(*key, row.clone());
            row
        });
        rows.collect()
    }
}

pub fn drawn(
    paint: &Paint,
    screen: &Screen,
    rows: &[RowCells],
    block: Option<CursorPlace>,
) -> Vec<Drawn> {
    let keys: Vec<u64> = rows
        .iter()
        .map(|item| {
            let links = row_links(paint, item.row);
            key(screen.grid(), item, links, paint.found, block)
        })
        .collect();
    let mut cache = paint.view.imp().rows.borrow_mut();
    cache.frame(&keys, |index| {
        let item = RowCells {
            y: 0.0,
            ..rows[index]
        };
        Drawn {
            under: node(paint, |paint| bg::backgrounds(paint, screen, &item)),
            over: node(paint, |paint| draw_row(paint, screen, &item, block)),
        }
    })
}

pub fn put(paint: &Paint, node: Option<&gsk::RenderNode>, y: f32) {
    let Some(node) = node else {
        return;
    };
    paint.snapshot.save();
    paint.snapshot.translate(&graphene::Point::new(0.0, y));
    paint.snapshot.append_node(node);
    paint.snapshot.restore();
}

fn node(paint: &Paint, draw: impl FnOnce(&Paint)) -> Option<gsk::RenderNode> {
    let snapshot = gtk::Snapshot::new();
    draw(&Paint {
        snapshot: &snapshot,
        ..*paint
    });
    snapshot.to_node()
}

fn key(
    grid: &Grid,
    item: &RowCells,
    links: &[LinkSpan],
    found: &Highlights,
    block: Option<CursorPlace>,
) -> u64 {
    let mut hasher = DefaultHasher::new();
    item.cells.hash(&mut hasher);
    if let Some(line) = grid.view_row(item.row) {
        (0..line.marked_width()).for_each(|col| line.marks(col).hash(&mut hasher));
    }
    for link in links {
        (link.start, link.end).hash(&mut hasher);
    }
    if grid.selection().is_some() {
        (0..item.cells.len())
            .filter(|col| grid.is_selected_in_view(item.row, *col))
            .for_each(|col| (SELECTED, col).hash(&mut hasher));
    }
    if !found.is_empty() {
        (0..item.cells.len())
            .filter_map(|col| Some((col, found.at(item.row, col)?)))
            .for_each(|place| place.hash(&mut hasher));
    }
    let covered = |place: &CursorPlace| isize::try_from(place.row) == Ok(item.row);
    let under = block.filter(covered);
    under
        .map(|place| (place.col, place.columns))
        .hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests;
