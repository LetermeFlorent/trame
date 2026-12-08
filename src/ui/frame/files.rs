use std::path::Path;
use std::sync::Arc;

use super::label::{fit_label, fit_label_start};
use super::{FrameInput, FrameLayout};
use crate::display::PanelSide;
use crate::files::{home_dir, short_path};
use crate::geometry::{Point, Rect};
use crate::locale::Strings;
use crate::session::SessionId;
use crate::text::{TextLayout, TextSystem};
use crate::ui::hit::Hit;
use crate::ui::metrics::UiMetrics;
use crate::workspace::FileRow;

const WIDTH: f32 = 220.0;
const MAX_SHARE: f32 = 0.4;
const PAD: f32 = 8.0;
const INDENT: f32 = 12.0;
const GAP: f32 = 4.0;
const OPEN_PAD: f32 = 14.0;
const OPEN_HEIGHT: f32 = 30.0;

#[derive(Clone, Debug)]
pub struct FilesFrame {
    pub rect: Rect,
    pub header: Rect,
    pub title: Option<(Arc<TextLayout>, f32)>,
    pub pick: Option<Rect>,
    pub open: Option<(Rect, Arc<TextLayout>)>,
    pub rows: Vec<FileRowFrame>,
    pub list: Rect,
}

#[derive(Clone, Debug)]
pub struct FileRowFrame {
    pub rect: Rect,
    pub index: usize,
    pub folder: bool,
    pub expanded: bool,
    pub fold: Rect,
    pub label: Arc<TextLayout>,
    pub label_x: f32,
}

pub struct FilesListing<'a> {
    pub strings: &'static Strings,
    pub folder: Option<&'a Path>,
    pub rows: &'a [FileRow],
    pub first: usize,
}

pub(super) fn carve(input: &FrameInput, content: Rect) -> (Option<Rect>, Rect) {
    if !input.workspace.file_tree.open {
        return (None, content);
    }
    let width = input
        .metrics
        .px(WIDTH)
        .min(content.width * MAX_SHARE)
        .round();
    match input.metrics.panel {
        PanelSide::Left => {
            let (files, rest) = content.split_left(width);
            (Some(files), rest)
        }
        PanelSide::Right => {
            let (rest, files) = content.split_left(content.width - width);
            (Some(files), rest)
        }
    }
}

pub fn file_rows_shown(rect: Rect, metrics: &UiMetrics) -> usize {
    let list = rect.height - metrics.px(UiMetrics::SIDEBAR_HEADER);
    (list / metrics.px(UiMetrics::SIDEBAR_ROW)).floor().max(1.0) as usize
}

impl FrameLayout {
    pub fn place_files(&mut self, text: &mut TextSystem, listing: &FilesListing) {
        let Some(rect) = self.files.as_ref().map(|files| files.rect) else {
            return;
        };
        self.files = Some(layout_files(text, &self.metrics, rect, listing));
    }

    pub(super) fn files_hit(&self, point: Point) -> Option<Hit> {
        let files = self
            .files
            .as_ref()
            .filter(|files| files.rect.contains(point))?;
        let on = |rect: Option<Rect>| rect.is_some_and(|rect| rect.contains(point));
        if on(files.pick) || on(files.open.as_ref().map(|(rect, _)| *rect)) {
            return Some(Hit::FilesPick);
        }
        let row = files.rows.iter().find(|row| row.rect.contains(point));
        Some(row.map_or(Hit::FilesPanel, |row| Hit::FileRow(row.index)))
    }
}

pub(super) fn empty_files(rect: Rect) -> FilesFrame {
    FilesFrame {
        rect,
        header: Rect::new(rect.x, rect.y, rect.width, 0.0),
        title: None,
        pick: None,
        open: None,
        rows: Vec::new(),
        list: rect,
    }
}

fn layout_files(
    text: &mut TextSystem,
    metrics: &UiMetrics,
    rect: Rect,
    listing: &FilesListing,
) -> FilesFrame {
    let pad = metrics.px(PAD);
    let (header, list) = rect.split_top(metrics.px(UiMetrics::SIDEBAR_HEADER));
    let button = metrics.px(UiMetrics::BUTTON);
    let shown = listing.folder.filter(|folder| folder.is_dir());
    let pick = shown.map(|_| header.square_at(header.right() - pad - button, button));
    let title_end = pick.map_or(header.right() - pad, |pick| pick.x - metrics.px(GAP));
    let room = title_end - header.x - pad;
    let title = match shown {
        Some(folder) => {
            let name = short_path(folder, home_dir().as_deref());
            fit_label_start(text, &name, metrics.strong(), room)
        }
        None => fit_label(text, listing.strings.file_tree, metrics.strong(), room),
    };
    let open = shown.is_none().then(|| {
        let label = text.layout(listing.strings.open_folder, metrics.strong());
        let width = (label.width + metrics.px(OPEN_PAD) * 2.0).min(list.width - pad * 2.0);
        let height = metrics.px(OPEN_HEIGHT);
        let rect = Rect::new(
            list.centered_x(width).round(),
            list.centered_y(height).round(),
            width,
            height,
        );
        (rect, label)
    });
    let rows = match shown {
        Some(_) => layout_rows(text, metrics, list, listing),
        None => Vec::new(),
    };
    FilesFrame {
        rect,
        header,
        title: Some((title, header.x + pad)),
        pick,
        open,
        rows,
        list,
    }
}

fn layout_rows(
    text: &mut TextSystem,
    metrics: &UiMetrics,
    list: Rect,
    listing: &FilesListing,
) -> Vec<FileRowFrame> {
    let height = metrics.px(UiMetrics::SIDEBAR_ROW);
    let icon = metrics.px(UiMetrics::ICON);
    let pad = metrics.px(PAD);
    let shown = (list.height / height).floor().max(1.0) as usize;
    let first = listing.first.min(listing.rows.len());
    listing.rows[first..]
        .iter()
        .take(shown)
        .enumerate()
        .map(|(offset, row)| {
            let rect = Rect::new(list.x, list.y + offset as f32 * height, list.width, height);
            let x = rect.x + pad + row.depth as f32 * metrics.px(INDENT);
            let fold = Rect::new(x, rect.centered_y(icon).round(), icon, icon);
            let label_x = fold.right() + metrics.px(GAP);
            let room = rect.right() - pad - label_x;
            FileRowFrame {
                rect,
                index: first + offset,
                folder: row.entry.folder,
                expanded: row.expanded,
                fold,
                label: fit_label(text, &row.entry.name, metrics.label(), room),
                label_x,
            }
        })
        .collect()
}

impl FrameLayout {
    pub fn mark_documents(&mut self, markdown: impl Fn(SessionId) -> bool) {
        let size = self.metrics.px(UiMetrics::BUTTON);
        let margin = self.metrics.px(PAD);
        for pane in &mut self.panes {
            pane.toggle = pane.active.filter(|id| markdown(*id)).map(|_| {
                let x = pane.body.right() - margin - size;
                Rect::new(x, pane.body.y + margin, size, size)
            });
        }
    }
}
