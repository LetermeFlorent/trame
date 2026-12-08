use std::cell::RefCell;
use std::path::PathBuf;

use super::FrameSources;
use crate::geometry::Point;
use crate::render::Scene;
use crate::session::Session;
use crate::text::TextSystem;
use crate::ui::frame::PaneFrame;
use crate::ui::terminal::{ScreenCopy, TerminalPaint, draw_terminal, drawn_rows};

impl FrameSources<'_> {
    fn session_cwd(&self, session: &Session) -> Option<PathBuf> {
        match self.cwd {
            Some(cwd) => cwd(session.id()),
            None => session.cwd(),
        }
    }
}

pub(super) fn draw_session(
    scene: &mut Scene,
    text: &mut TextSystem,
    pane: &PaneFrame,
    sources: &FrameSources,
) {
    let theme = &sources.theme.tinted(pane.tint);
    let Some(session) = pane.active.and_then(|id| sources.sessions.get(&id)) else {
        return;
    };
    let scroll = sources.motion.scroll_offset(session.id());
    let cwd = sources.links.and_then(|_| sources.session_cwd(session));
    let mut cache = sources.links.map(RefCell::borrow_mut);
    let (screen, links) = {
        let terminal = session.terminal();
        let shown = drawn_rows(terminal.screen(), scroll);
        let links = cache.as_mut().map_or(&[][..], |cache| {
            cache.spans(session.id(), &terminal, shown, cwd.as_deref())
        });
        (
            ScreenCopy::of(terminal.screen(), scroll).with_session(session.id().0),
            links,
        )
    };
    let paint = TerminalPaint {
        screen: &screen,
        origin: Point::new(pane.terminal.x, pane.terminal.y),
        focused: pane.focused && sources.view.window_focused,
        scroll,
        selected: &|row, col| screen.is_selected(row, col),
        links,
        preedit: sources.view.preedit.as_ref().filter(|_| pane.focused),
    };
    scene.push_clip(pane.body);
    draw_terminal(scene, text, theme, &paint);
    scene.pop_clip();
}
