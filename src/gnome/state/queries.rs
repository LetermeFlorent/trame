use std::collections::{HashMap, HashSet};

use trame::desk::{Desk, Grids};
use trame::host::power::Shown;
use trame::input::Keymap;
use trame::session::SessionId;
use trame::text::TextSystem;
use trame::ui::{FrameInput, FrameLayout, Motion, UiMetrics};

use super::WindowState;

impl WindowState {
    pub fn modal_open(&self) -> bool {
        self.picture_open || self.desk.closing.is_some()
    }

    pub fn keymap(&mut self) -> &Keymap {
        let prefs = &self.desk.preferences.shortcuts;
        let platform = self.metrics.platform;
        let rebuild = self.keymap.as_ref().is_none_or(|(saved, _)| saved != prefs);
        if rebuild {
            self.keymap = Some((prefs.clone(), Keymap::new(platform, prefs)));
        }
        &self.keymap.as_ref().unwrap().1
    }

    pub fn tab_title(&self, id: SessionId) -> String {
        title_of(&self.desk, &self.labels, id)
    }

    pub fn grids(&self) -> Grids {
        let (cw, ch) = (self.cell_size.0.max(1.0), self.cell_size.1.max(1.0));
        let mut grids = Grids::default();
        for pane in &self.frame.panes {
            let rows = (pane.grid_area.height / ch).floor().max(1.0) as usize;
            let cols = (pane.grid_area.width / cw).floor().max(1.0) as usize;
            let measured = pane.active.and_then(|id| self.view_grids.get(&id));
            let size = measured.copied().unwrap_or((rows, cols));
            grids.add_pane(&pane.tabs, pane.active, size);
        }
        grids
    }

    pub fn mark_sessions(&mut self) {
        let sessions = &self.desk.sessions;
        self.frame
            .mark_working(&self.desk.workspace, |id| sessions.working(id));
    }

    pub fn sync_rest(&mut self) {
        let shown: HashSet<SessionId> = self.frame.panes.iter().filter_map(|p| p.active).collect();
        let tabs = self.desk.sessions.map().iter().filter_map(|(&id, s)| {
            Some(Shown {
                id,
                shell: s.shell_id()?,
                shown: shown.contains(&id),
            })
        });
        self.desk.power.set_tabs(tabs);
    }
}

pub(super) fn initial_frame(
    text: &mut TextSystem,
    desk: &Desk,
    size: (f32, f32),
    metrics: UiMetrics,
    motion: &mut Motion,
) -> FrameLayout {
    let title = |_: SessionId| String::new();
    let input = FrameInput {
        workspace: &desk.workspace,
        width: size.0,
        height: size.1,
        metrics,
        maximized: false,
        fullscreen: false,
        title: &title,
        folder: None,
        update: None,
        unsaved: !desk.saver.keeps_session(),
        update_failed: false,
        strings: desk.strings,
        peek: false,
    };
    let frame = FrameLayout::compute_with(text, &input, motion);
    motion.finish_layout();
    frame
}

pub(super) fn title_of(desk: &Desk, labels: &HashMap<SessionId, String>, id: SessionId) -> String {
    match desk.workspace.tab_name(id) {
        Some(name) => name.to_owned(),
        None => labels
            .get(&id)
            .cloned()
            .unwrap_or_else(|| desk.sessions.label(id)),
    }
}
