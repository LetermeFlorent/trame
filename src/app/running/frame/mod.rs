mod grids;
mod loader;
mod paint;
mod style;
mod system;
mod work;

use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use winit::window::Window;

use trame::desk::Sessions;
use trame::locale::Strings;
use trame::session::SessionId;
use trame::text::TextSystem;
use trame::ui::frame::PaneFrame;
use trame::ui::{FrameInput, FrameLayout, Motion, UiMetrics};
use trame::workspace::{Instance, Workspace};

use super::Running;
use crate::app::window;
pub(super) use loader::Loader;

pub(super) struct LayoutInput<'a> {
    pub(super) workspace: &'a Workspace,
    pub(super) window: &'a Window,
    pub(super) metrics: UiMetrics,
    pub(super) folder: Option<&'a Path>,
    pub(super) update: Option<&'a str>,
    pub(super) unsaved: bool,
    pub(super) update_failed: bool,
    pub(super) strings: &'static Strings,
    pub(super) peek: bool,
}

pub(super) fn compute(
    text: &mut TextSystem,
    layout: &LayoutInput,
    motion: &mut Motion,
    title: &dyn Fn(SessionId) -> String,
) -> FrameLayout {
    let size = layout.window.inner_size();
    let input = FrameInput {
        workspace: layout.workspace,
        width: size.width as f32,
        height: size.height as f32,
        metrics: layout.metrics,
        maximized: layout.window.is_maximized(),
        fullscreen: layout.window.fullscreen().is_some(),
        title,
        folder: layout.folder,
        update: layout.update,
        unsaved: layout.unsaved,
        update_failed: layout.update_failed,
        strings: layout.strings,
        peek: layout.peek,
    };
    let frame = FrameLayout::compute_with(text, &input, motion);
    motion.finish_layout();
    frame
}

fn title_of(
    workspace: &Workspace,
    labels: &HashMap<SessionId, String>,
    sessions: &Sessions,
    id: SessionId,
) -> String {
    let editor = workspace.tab_editor(id);
    let file = editor.map(|path| path.file_name().unwrap_or(path.as_os_str()));
    match (workspace.tab_name(id), file) {
        (Some(name), _) => name.to_owned(),
        (None, Some(file)) => file.to_string_lossy().into_owned(),
        (None, None) => labels
            .get(&id)
            .cloned()
            .unwrap_or_else(|| sessions.label(id)),
    }
}

impl Running {
    pub(super) fn relayout(&mut self) {
        if !window::has_area(&self.window) {
            return;
        }
        self.refresh_labels();
        let title =
            |id: SessionId| title_of(&self.desk.workspace, &self.labels, &self.desk.sessions, id);
        let folder = self.desk.active_folder();
        let update = self
            .desk
            .update
            .offer
            .as_ref()
            .map(|offer| offer.label(self.desk.strings));
        let layout = LayoutInput {
            workspace: &self.desk.workspace,
            window: &self.window,
            metrics: self.metrics,
            folder: folder.as_deref(),
            update: update.as_deref(),
            unsaved: !self.desk.saver.keeps_session(),
            update_failed: self.desk.update.failed,
            strings: self.desk.strings,
            peek: self.peek,
        };
        self.motion.tick(Instant::now());
        self.frame = compute(&mut self.text, &layout, &mut self.motion, &title);
        self.mark_sessions();
        self.sync_documents();
        self.place_files();
        self.frame.blocked = self.loader.is_some();
        self.place_editor();
        self.place_menu();
        self.place_settings();
        self.place_message();
        self.desk.resize_shells(&self.grids());
        self.sync_rest();
        self.refresh_hover();
    }

    fn refresh_labels(&mut self) {
        let visible = self.desk.workspace.active_instance().map(Instance::tabs);
        self.labels = visible
            .unwrap_or_default()
            .into_iter()
            .map(|id| (id, self.desk.sessions.label(id)))
            .collect();
    }

    fn mark_sessions(&mut self) {
        let sessions = &self.desk.sessions;
        self.frame
            .mark_working(&self.desk.workspace, |id| sessions.working(id));
        self.frame
            .mark_waiting(&self.desk.workspace, |id| sessions.is_waiting(id));
        self.frame
            .mark_offline(&mut self.text, self.desk.strings, |id| sessions.offline(id));
    }

    pub(super) fn pane_showing(&self, id: SessionId) -> Option<&PaneFrame> {
        self.frame.panes.iter().find(|pane| pane.active == Some(id))
    }

    pub(super) fn tab_title(&self, id: SessionId) -> String {
        title_of(&self.desk.workspace, &self.labels, &self.desk.sessions, id)
    }
}
