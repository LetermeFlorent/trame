mod session;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

use crate::files::IconStore;
use crate::render::Scene;
use crate::session::{Session, SessionId};
use crate::text::TextSystem;
use crate::theme::Theme;
use crate::ui::chrome::{self, ChromeInput, HoverPreviewFrame, LoaderView, PictureFrame};
use crate::ui::drop::{DragView, draw_drag};
use crate::ui::frame::{FrameLayout, PaneFrame};
use crate::ui::hit::Hit;
use crate::ui::motion::Motion;
use crate::ui::terminal::Preedit;
use crate::ui::terminal::links::LinkCache;
use crate::workspace::Document;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameView {
    pub hover: Option<Hit>,
    pub pressed: Option<Hit>,
    pub window_focused: bool,
    pub preedit: Option<Preedit>,
}

impl FrameView {
    pub fn focused() -> Self {
        Self {
            window_focused: true,
            ..Self::default()
        }
    }
}

pub struct FrameSources<'a> {
    pub theme: &'a Theme,
    pub frame: &'a FrameLayout,
    pub view: &'a FrameView,
    pub sessions: &'a HashMap<SessionId, Session>,
    pub documents: &'a HashMap<SessionId, Document>,
    pub motion: &'a Motion,
    pub drag: Option<&'a DragView>,
    pub loader: Option<&'a LoaderView<'a>>,
    pub icons: &'a IconStore,
    pub links: Option<&'a RefCell<LinkCache>>,
    pub cwd: Option<&'a dyn Fn(SessionId) -> Option<PathBuf>>,
    pub picture: Option<PictureFrame>,
    pub preview: Option<HoverPreviewFrame<'a>>,
}

impl FrameSources<'_> {
    fn chrome<'b>(&'b self, theme: &'b Theme) -> ChromeInput<'b> {
        ChromeInput {
            theme,
            frame: self.frame,
            view: self.view,
            motion: self.motion,
            icons: self.icons,
        }
    }
}

pub fn draw_frame(scene: &mut Scene, text: &mut TextSystem, sources: &FrameSources) {
    let input = sources.chrome(sources.theme);
    chrome::draw_chrome(scene, text, &input);
    if let Some(links) = sources.links {
        links.borrow_mut().keep(sources.sessions);
    }
    for pane in &sources.frame.panes {
        draw_body(scene, text, pane, sources);
    }
    chrome::draw_above_panes(scene, text, &input);
    draw_overlays(scene, text, &input, sources);
    if let Some(loader) = sources.loader {
        chrome::draw_loader(scene, text, &input, loader);
    }
}

fn draw_overlays(
    scene: &mut Scene,
    text: &mut TextSystem,
    input: &ChromeInput,
    sources: &FrameSources,
) {
    let frame = sources.frame;
    chrome::draw_editor(scene, text, input);
    chrome::draw_settings(scene, text, input);
    chrome::draw_menu(scene, text, input);
    if !frame.blocked
        && sources.picture.is_none()
        && sources.drag.is_none()
        && frame.menu.is_none()
        && frame.editor.is_none()
        && frame.settings.is_none()
        && frame.message.is_none()
    {
        chrome::draw_hover_preview(scene, text, input, sources.preview);
    }
    chrome::draw_picture(scene, text, input, sources.picture);
    chrome::draw_message(scene, text, input);
    match sources.drag {
        Some(drag) => draw_drag(scene, text, input, drag),
        None if frame.menu.is_none() && sources.picture.is_none() => {
            chrome::draw_tooltip(scene, text, input)
        }
        None => {}
    }
}

fn draw_body(scene: &mut Scene, text: &mut TextSystem, pane: &PaneFrame, sources: &FrameSources) {
    let theme = &sources.theme.tinted(pane.tint);
    if pane.radius > 0.0 {
        let line = sources.frame.metrics.line();
        scene.border(pane.card, theme.border_strong, pane.radius, line);
    } else {
        scene.fill(pane.body, theme.terminal, 0.0);
    }
    if let Some(document) = pane.active.and_then(|id| sources.documents.get(&id)) {
        let input = sources.chrome(theme);
        chrome::draw_document(scene, text, &input, pane, document);
        return;
    }
    session::draw_session(scene, text, pane, sources);
}
