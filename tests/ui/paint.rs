use trame::files::IconStore;
use trame::geometry::Rect;
use trame::render::Scene;
use trame::text::TextSystem;
use trame::theme::Theme;
use trame::ui::chrome::ChromeInput;
use trame::ui::{FrameLayout, FrameView, Hit, Motion};

pub struct Look<'a> {
    pub theme: &'a Theme,
    pub hover: Option<Hit>,
}

impl<'a> Look<'a> {
    pub fn still(theme: &'a Theme) -> Self {
        Self { theme, hover: None }
    }
}

pub fn paint_with(
    text: &mut TextSystem,
    frame: &FrameLayout,
    look: Look,
    draw: impl FnOnce(&mut Scene, &mut TextSystem, &ChromeInput),
) -> Scene {
    let view = FrameView {
        hover: look.hover,
        pressed: None,
        window_focused: true,
        preedit: None,
    };
    let motion = Motion::default();
    let input = ChromeInput {
        theme: look.theme,
        frame,
        view: &view,
        motion: &motion,
        icons: &IconStore::default(),
    };
    let mut scene = Scene::new(frame.bounds.width, frame.bounds.height);
    draw(&mut scene, text, &input);
    scene
}

#[track_caller]
pub fn bubble_beside(scene: &Scene, theme: &Theme, rail: Rect, middle: f32) -> f32 {
    let bubble = scene
        .quads()
        .iter()
        .find(|quad| quad.color == theme.chrome.to_array())
        .expect("a bubble is drawn");
    let [x, y, width, height] = bubble.rect;
    assert!(x >= rail.right());
    assert!(y <= middle && y + height >= middle);
    width
}
