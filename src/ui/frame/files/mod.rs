mod layout;

use std::path::Path;
use std::sync::Arc;

use super::{FrameInput, FrameLayout};
use crate::display::PanelSide;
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
const GAP: f32 = 4.0;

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
        self.files = Some(layout::layout_files(text, &self.metrics, rect, listing));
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
