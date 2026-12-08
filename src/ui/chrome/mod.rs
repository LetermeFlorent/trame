mod document;
mod files;
mod icons;
pub mod logo;
mod overlay;
mod painter;
mod sidebar;
mod tabbar;
mod titlebar;

pub use document::{document_line, document_rows, document_style, draw_document};
pub use icons::Icon;
pub use overlay::{
    HoverPreviewFrame, LoaderProgress, LoaderView, PictureButton, PictureFrame, draw_editor,
    draw_hover_preview, draw_loader, draw_menu, draw_message, draw_picture, draw_settings,
    draw_tooltip, hover_preview_limit, picture_area_limit, picture_close_rect, place_hover_preview,
    place_picture, place_picture_open,
};

use self::overlay::draw_offline;
use self::painter::{Painter, Press, centered};
use crate::files::IconStore;
use crate::render::Scene;
use crate::text::TextSystem;
use crate::theme::Theme;
use crate::ui::frame::FrameLayout;
use crate::ui::hit::Hit;
use crate::ui::metrics::UiMetrics;
use crate::ui::motion::Motion;
use crate::ui::paint::FrameView;

const ACTIVE_DIVIDER: f32 = 2.0;

pub struct ChromeInput<'a> {
    pub theme: &'a Theme,
    pub frame: &'a FrameLayout,
    pub view: &'a FrameView,
    pub motion: &'a Motion,
    pub icons: &'a IconStore,
}

pub fn draw_chrome(scene: &mut Scene, text: &mut TextSystem, input: &ChromeInput) {
    let frame = input.frame;
    let mut painter = Painter::new(scene, text, input);
    let shown = frame.side.width > 0.0;
    titlebar::draw(&mut painter, &frame.title_bar, shown, frame.files.is_some());
    if let Some(files) = &frame.files {
        files::draw(&mut painter, files);
    }
    if shown && !floating(frame) {
        draw_clipped_side(&mut painter, frame);
    }
    for pane in &frame.panes {
        tabbar::draw(&mut painter, pane);
    }
}

pub fn draw_above_panes(scene: &mut Scene, text: &mut TextSystem, input: &ChromeInput) {
    draw_offline(scene, text, input);
    let (theme, frame, view) = (input.theme, input.frame, input.view);
    let active =
        |hit: Hit| view.pressed == Some(hit) || (view.pressed.is_none() && view.hover == Some(hit));
    let grow = ((frame.metrics.px(ACTIVE_DIVIDER) - frame.metrics.line()) / 2.0).max(0.0);
    for (index, divider) in frame.dividers.iter().enumerate() {
        match active(Hit::Divider(index)) {
            true => scene.fill(divider.widened(grow), theme.accent, 0.0),
            false => scene.fill(divider.rect, theme.border, 0.0),
        }
    }
    if floating(frame) {
        draw_clipped_side(&mut Painter::new(scene, text, input), frame);
    }
    if active(Hit::SidebarEdge) {
        let grab = frame.metrics.px(UiMetrics::DIVIDER_GRAB);
        let edge = frame.sidebar_edge().inset_by(grab - grow, 0.0);
        scene.fill(edge, theme.accent, 0.0);
    }
}

fn floating(frame: &FrameLayout) -> bool {
    frame.side.intersect(frame.content).width > 0.0
}

fn draw_clipped_side(painter: &mut Painter, frame: &FrameLayout) {
    painter.scene.push_clip(frame.side);
    draw_side(painter, frame);
    painter.scene.pop_clip();
}

fn draw_side(painter: &mut Painter, frame: &FrameLayout) {
    sidebar::draw_panel(painter, frame.side);
    if let Some(rail) = &frame.rail {
        painter.scene.push_opacity(1.0 - frame.reveal);
        sidebar::draw_rail(painter, rail);
        painter.scene.pop_opacity();
    }
    if let Some(sidebar) = &frame.sidebar {
        painter.scene.push_opacity(frame.reveal);
        sidebar::draw(painter, sidebar);
        painter.scene.pop_opacity();
    }
    let open = frame.settings.is_some();
    sidebar::draw_footer(painter, &frame.footer, open, frame.reveal);
}
