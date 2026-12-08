use std::sync::Arc;

use super::{FileRowFrame, FilesFrame, FilesListing, GAP, PAD};
use crate::files::{home_dir, short_path};
use crate::geometry::Rect;
use crate::text::{TextLayout, TextSystem};
use crate::ui::frame::label::{fit_label, fit_label_start};
use crate::ui::metrics::UiMetrics;

const INDENT: f32 = 12.0;
const OPEN_PAD: f32 = 14.0;
const OPEN_HEIGHT: f32 = 30.0;

pub(super) fn layout_files(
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
    let rows = match shown {
        Some(_) => layout_rows(text, metrics, list, listing),
        None => Vec::new(),
    };
    FilesFrame {
        rect,
        toggle: Rect::default(),
        toggle_label: None,
        header,
        title: Some((title, header.x + pad)),
        pick,
        open: shown
            .is_none()
            .then(|| open_button(text, metrics, list, listing)),
        rows,
        list,
    }
}

fn open_button(
    text: &mut TextSystem,
    metrics: &UiMetrics,
    list: Rect,
    listing: &FilesListing,
) -> (Rect, Arc<TextLayout>) {
    let pad = metrics.px(PAD);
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
