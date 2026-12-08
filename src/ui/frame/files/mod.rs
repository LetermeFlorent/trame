mod layout;

use std::path::Path;
use std::sync::Arc;

use super::{FrameInput, FrameLayout};
use crate::geometry::{Point, Rect};
use crate::locale::Strings;
use crate::session::SessionId;
use crate::text::{TextLayout, TextSystem};
use crate::ui::hit::Hit;
use crate::ui::metrics::UiMetrics;
use crate::workspace::FileRow;

const PAD: f32 = 8.0;
const GAP: f32 = 4.0;
const MIN_PART: f32 = 60.0;

#[derive(Clone, Debug)]
pub struct FilesFrame {
    pub rect: Rect,
    pub toggle: Rect,
    pub toggle_label: Option<Arc<TextLayout>>,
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

pub(super) fn carve(input: &FrameInput, area: Rect) -> (Rect, FilesFrame) {
    let toggle_height = input.metrics.px(UiMetrics::SIDEBAR_ROW);
    let (rest, toggle) = area.split_top(area.height - toggle_height);
    if !input.workspace.file_tree.open {
        let tree = Rect::new(rest.x, rest.bottom(), rest.width, 0.0);
        return (rest, empty_files(tree, toggle));
    }
    let room = rest.height / input.metrics.scale;
    let height = input
        .metrics
        .px(tree_height(input.workspace.file_tree.height, room));
    let (list, tree) = rest.split_top(rest.height - height);
    (list, empty_files(tree, toggle))
}

pub fn tree_height(stored: Option<f32>, room: f32) -> f32 {
    let wanted = stored.unwrap_or(room / 2.0);
    let most = (room - MIN_PART).max(MIN_PART);
    wanted.clamp(MIN_PART, most).min(room).max(0.0)
}

pub fn file_rows_shown(rect: Rect, metrics: &UiMetrics) -> usize {
    let list = rect.height - metrics.px(UiMetrics::SIDEBAR_HEADER);
    (list / metrics.px(UiMetrics::SIDEBAR_ROW)).floor().max(1.0) as usize
}

impl FrameLayout {
    pub fn place_files(&mut self, text: &mut TextSystem, listing: &FilesListing) {
        let Some(files) = self.files.as_ref() else {
            return;
        };
        let mut placed = match files.rect.height > 0.0 {
            true => layout::layout_files(text, &self.metrics, files.rect, listing),
            false => files.clone(),
        };
        placed.toggle = files.toggle;
        placed.toggle_label = Some(text.layout(listing.strings.file_tree, self.metrics.label()));
        self.files = Some(placed);
    }

    pub(super) fn files_hit(&self, point: Point) -> Option<Hit> {
        let files = self.files.as_ref()?;
        if files.toggle.contains(point) {
            return Some(Hit::FilesToggle);
        }
        if files.split(&self.metrics).contains(point) {
            return Some(Hit::FilesSplit);
        }
        if !files.rect.contains(point) {
            return None;
        }
        let on = |rect: Option<Rect>| rect.is_some_and(|rect| rect.contains(point));
        if on(files.pick) || on(files.open.as_ref().map(|(rect, _)| *rect)) {
            return Some(Hit::FilesPick);
        }
        let row = files.rows.iter().find(|row| row.rect.contains(point));
        Some(row.map_or(Hit::FilesPanel, |row| Hit::FileRow(row.index)))
    }
}

impl FilesFrame {
    pub fn split(&self, metrics: &UiMetrics) -> Rect {
        if self.rect.height <= 0.0 {
            return Rect::default();
        }
        let grab = metrics.px(UiMetrics::DIVIDER_GRAB);
        Rect::new(self.rect.x, self.rect.y, self.rect.width, 0.0).inset_by(0.0, -grab)
    }
}

fn empty_files(rect: Rect, toggle: Rect) -> FilesFrame {
    FilesFrame {
        rect,
        toggle,
        toggle_label: None,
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
