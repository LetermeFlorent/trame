mod bars;
mod boxes;
mod drop;
mod editor;
mod finder;
mod logo;
mod motion;
mod overlay;
mod paint;
mod picture;
#[cfg(unix)]
#[path = "../support/private_state.rs"]
mod private_state;
#[path = "../support/random.rs"]
mod random;
mod sidebar;
mod terminal;

use trame::locale::Language;
use trame::session::SessionId;
use trame::text::{DEFAULT_LINE_HEIGHT, TextSystem};
use trame::theme::Hsv;
use trame::ui::{FrameInput, FrameLayout, Motion, SidebarMode, UiMetrics};
use trame::workspace::Workspace;

pub const WIDTH: f32 = 1200.0;
pub const HEIGHT: f32 = 700.0;
const FONT_SIZE: f32 = 14.0;
pub const TEAL: Hsv = Hsv {
    hue: 0.5,
    saturation: 0.5,
    value: 0.5,
};

pub fn workspace() -> Workspace {
    let mut workspace = Workspace::new();
    workspace.add_instance(None, SessionId(1));
    workspace.add_tab(SessionId(2));
    workspace.add_instance(None, SessionId(3));
    workspace.active = 0;
    workspace
}

pub fn closed_sidebar() -> Workspace {
    let mut workspace = workspace();
    workspace.sidebar = SidebarMode::Rail;
    workspace
}

pub fn text_system() -> TextSystem {
    TextSystem::new(FONT_SIZE, DEFAULT_LINE_HEIGHT).expect("a monospace font is installed")
}

fn title(id: SessionId) -> String {
    format!("tab {}", id.0)
}

pub fn frame_with_motion(
    text: &mut TextSystem,
    workspace: &Workspace,
    motion: &mut Motion,
) -> FrameLayout {
    frame_with_motion_and_metrics(text, workspace, motion, UiMetrics::new(1.0))
}

pub fn frame_at_scale(text: &mut TextSystem, workspace: &Workspace, scale: f32) -> FrameLayout {
    frame_with_metrics(text, workspace, UiMetrics::new(scale))
}

pub fn frame_with_metrics(
    text: &mut TextSystem,
    workspace: &Workspace,
    metrics: UiMetrics,
) -> FrameLayout {
    frame_with_motion_and_metrics(text, workspace, &mut Motion::default(), metrics)
}

fn frame_with_motion_and_metrics(
    text: &mut TextSystem,
    workspace: &Workspace,
    motion: &mut Motion,
    metrics: UiMetrics,
) -> FrameLayout {
    FrameLayout::compute_with(text, &input(workspace, metrics), motion)
}

pub fn input(workspace: &Workspace, metrics: UiMetrics) -> FrameInput<'_> {
    FrameInput {
        workspace,
        width: WIDTH,
        height: HEIGHT,
        metrics,
        maximized: false,
        fullscreen: false,
        title: &title,
        folder: None,
        update: None,
        peek: false,
        unsaved: false,
        update_failed: false,
        strings: Language::English.strings(),
    }
}

pub fn frame(text: &mut TextSystem, workspace: &Workspace) -> FrameLayout {
    frame_with_motion(text, workspace, &mut Motion::default())
}
