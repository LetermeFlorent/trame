use super::{Icon, Painter, Press, centered};
use crate::geometry::Rect;
use crate::theme::Emblem;
use crate::ui::frame::{FileRowFrame, FilesFrame};
use crate::ui::hit::Hit;
use crate::ui::metrics::UiMetrics;

pub(super) fn draw(painter: &mut Painter, files: &FilesFrame) {
    let theme = painter.theme;
    let line = painter.metrics.line();
    let top = |rect: Rect| Rect::new(rect.x, rect.y, rect.width, line);
    if files.rect.height > 0.0 {
        let color = match painter.state(Hit::FilesSplit) {
            Press::Idle => theme.border,
            _ => theme.accent,
        };
        painter.rule(top(files.rect), color);
    }
    painter.rule(top(files.toggle), theme.border);
    draw_toggle(painter, files);
    painter.scene.push_clip(files.rect);
    if let Some((title, title_x)) = &files.title {
        painter.label(title, *title_x, files.header, theme.text_muted);
    }
    if let Some(pick) = files.pick {
        painter.button(pick, Hit::FilesPick, Icon::Emblem(Emblem::Folder));
    }
    if let Some((rect, label)) = &files.open {
        let radius = painter.metrics.px(UiMetrics::RADIUS);
        painter.shaded_fill(*rect, Hit::FilesPick, theme.accent, radius);
        let x = rect.centered_x(label.width);
        painter.label(label, x, *rect, theme.accent.ink());
    }
    for row in &files.rows {
        draw_row(painter, row);
    }
    painter.scene.pop_clip();
}

fn draw_toggle(painter: &mut Painter, files: &FilesFrame) {
    let theme = painter.theme;
    let glow = painter.press_fill(files.toggle, Hit::FilesToggle, 0.0);
    let Some(label) = &files.toggle_label else {
        return;
    };
    let icon = painter.metrics.px(UiMetrics::ICON);
    let gap = painter.metrics.px(UiMetrics::TAB_PADDING);
    let x = files.toggle.centered_x(icon + gap + label.width).round();
    let fold = centered(
        Rect::new(x, files.toggle.y, icon, files.toggle.height),
        icon,
    );
    let color = theme.muted_text(glow);
    let folded = files.rect.height <= 0.0;
    painter.icon(Icon::Fold { folded }, fold, color);
    painter.label(label, x + icon + gap, files.toggle, color);
}

fn draw_row(painter: &mut Painter, row: &FileRowFrame) {
    let theme = painter.theme;
    let hit = Hit::FileRow(row.index);
    let glow = painter.press_fill(row.rect, hit, 0.0);
    if row.folder {
        let icon = Icon::Fold {
            folded: !row.expanded,
        };
        painter.icon(icon, row.fold, theme.text_faint);
    }
    painter.label(
        &row.label,
        row.label_x,
        row.rect,
        theme.label_text(false, glow),
    );
}
