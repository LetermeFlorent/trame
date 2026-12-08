use super::{Icon, Painter};
use crate::display::PanelSide;
use crate::geometry::Rect;
use crate::theme::Emblem;
use crate::ui::frame::{FileRowFrame, FilesFrame};
use crate::ui::hit::Hit;
use crate::ui::metrics::UiMetrics;

pub(super) fn draw(painter: &mut Painter, files: &FilesFrame) {
    let theme = painter.theme;
    let line = painter.metrics.line();
    painter.rule(files.rect, theme.chrome);
    let x = match painter.metrics.panel {
        PanelSide::Left => files.rect.right() - line,
        PanelSide::Right => files.rect.x,
    };
    painter.rule(
        Rect::new(x, files.rect.y, line, files.rect.height),
        theme.border,
    );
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
