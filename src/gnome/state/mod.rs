mod layout;
mod lifecycle;
mod picked;
pub mod prefs;
mod queries;
mod shortcuts;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use trame::desk::{Desk, DeskSetup};
use trame::geometry::Point;
use trame::host::update::UpdateStatus;
use trame::input::{Keymap, Overrides};
use trame::session::SessionId;
use trame::text::{DEFAULT_LINE_HEIGHT, TextSystem};
use trame::ui::{FrameLayout, Motion, UiMetrics, frame::ShortcutsView};
use winit::keyboard::ModifiersState;

const START_CELL: (f32, f32) = (8.0, 17.0);

type InitGeom = ((f32, f32), f32, UiMetrics);
type InitParts = (Desk, TextSystem, FrameLayout, Motion);

pub struct WindowState {
    pub desk: Desk,
    pub text: TextSystem,
    pub metrics: UiMetrics,
    pub window_scale: f32,
    pub window_size: (f32, f32),
    pub frame_size: (f32, f32),
    pub maximized: bool,
    pub fullscreen: bool,
    pub hidden: bool,
    pub minimized: bool,
    pub update: UpdateStatus,
    pub cell_size: (f32, f32),
    pub view_grids: HashMap<SessionId, (usize, usize)>,
    pub(super) keymap: Option<(Overrides, Keymap)>,
    pub(super) labels: HashMap<SessionId, String>,
    pub frame: FrameLayout,
    pub motion: Motion,
    pub focused: bool,
    pub pointer: Option<Point>,
    pub wheel: f32,
    pub keys: Option<ShortcutsView>,
    pub modifiers: ModifiersState,
    pub picture_open: bool,
    pub raise: bool,
}

impl WindowState {
    pub fn new(setup: DeskSetup, size: (f32, f32), scale: f32) -> Result<Self, String> {
        let font_px = setup.preferences.font_pixels(scale);
        let mut text = TextSystem::new(font_px, DEFAULT_LINE_HEIGHT)
            .map_err(|e| format!("fonts unavailable: {e}"))?;
        let mut metrics = setup.preferences.ui_metrics(scale, 0.0);
        metrics.scale = scale;
        let desk = Desk::new(setup);
        let mut motion = Motion::default();
        let frame = queries::initial_frame(&mut text, &desk, size, metrics, &mut motion);
        Ok(Self::build(
            (desk, text, frame, motion),
            (size, scale, metrics),
        ))
    }

    fn build((desk, text, frame, motion): InitParts, (size, scale, metrics): InitGeom) -> Self {
        Self {
            desk,
            text,
            metrics,
            window_scale: scale,
            window_size: size,
            frame_size: size,
            maximized: false,
            fullscreen: false,
            hidden: false,
            minimized: false,
            update: UpdateStatus::Done,
            cell_size: START_CELL,
            view_grids: HashMap::new(),
            keymap: None,
            labels: HashMap::new(),
            frame,
            motion,
            focused: true,
            pointer: None,
            wheel: 0.0,
            keys: None,
            modifiers: ModifiersState::empty(),
            picture_open: false,
            raise: false,
        }
    }
}
