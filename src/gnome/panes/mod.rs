mod drop;
mod flexes;
mod handle;
mod mark;
mod spots;
#[cfg(test)]
mod tests;
mod tree;

use std::collections::HashMap;
use std::rc::Rc;

use adw::prelude::*;
use trame::desk::Desk;
use trame::session::SessionId;
use trame::workspace::{InstanceId, Node, PaneId};

use super::editor::Editor;
use super::picture::PictureOverlay;
use super::state::WindowState;
use super::tabs::Leaf;
use super::view::TermView;
use super::window::WindowCtx;

pub use drop::{attach_drop, wire_bar_drop, wire_body_drop};
pub use mark::overlay_area;
pub use spots::session_at;
pub use tree::detach;

pub type ConfigureViewFn<'a> = &'a mut dyn FnMut(SessionId, &TermView);

pub struct PaneViews {
    root: adw::Bin,
    views: HashMap<SessionId, TermView>,
    editors: HashMap<SessionId, Editor>,
    leaves: HashMap<PaneId, Leaf>,
    shape: Option<(InstanceId, Node)>,
    focused: Option<SessionId>,
    mark: mark::MarkLayer,
}

impl PaneViews {
    pub fn new() -> Self {
        let root = adw::Bin::new();
        root.set_hexpand(true);
        root.set_vexpand(true);
        Self {
            root,
            views: HashMap::new(),
            editors: HashMap::new(),
            leaves: HashMap::new(),
            shape: None,
            focused: None,
            mark: mark::MarkLayer::default(),
        }
    }

    pub fn widget(&self) -> &adw::Bin {
        &self.root
    }

    pub fn sync_modals(&self, state: &WindowState, picture: &PictureOverlay) {
        let blocked = picture.is_open() || state.modal_open();
        for view in self.views.values() {
            view.set_picture_open(blocked);
        }
    }

    pub fn sync(&mut self, ctx: &Rc<WindowCtx>, redraw: bool, configure: ConfigureViewFn) {
        let state = ctx.state.borrow();
        keep_views(&mut self.views, &state.desk, configure);
        keep_editors(&mut self.editors, &state.desk);
        let Some(inst) = state.desk.workspace.active_instance() else {
            return;
        };
        self.leaves.retain(|id, _| inst.panes.contains_key(id));
        for (&id, pane) in &inst.panes {
            let leaf = self.leaves.entry(id).or_insert_with(|| Leaf::new(ctx, id));
            leaf.sync(pane, (&self.views, &self.editors), &state);
            if let Some(tab) = pane.active_tab() {
                self.style(tab, &state, redraw);
            }
        }
        let kept = (self.shape.as_ref())
            .is_some_and(|(id, root)| *id == inst.id && flexes::same_shape(root, &inst.root));
        if !kept {
            let tree = tree::build(ctx, &inst.root, Vec::new(), &self.leaves);
            self.root.set_child(Some(&tree));
            self.shape = Some((inst.id, flexes::structure(&inst.root)));
            self.focused = None;
        }
        self.focus(state.desk.workspace.active_tab());
        drop(state);
        let mut s = ctx.state.borrow_mut();
        s.view_grids.retain(|id, _| self.views.contains_key(id));
        if let Some(cell) = self.views.values().next().map(TermView::cell_size) {
            s.cell_size = cell;
        }
    }

    fn style(&self, id: SessionId, state: &WindowState, redraw: bool) {
        let Some(view) = self.views.get(&id) else {
            return;
        };
        let desk = &state.desk;
        view.set_theme(desk.theme.tinted(desk.workspace.tint_of(id)));
        view.set_font_size(desk.preferences.font_size);
        view.set_detect_links(desk.preferences.detect_links);
        view.set_cwd(desk.sessions.cwd(id));
        view.set_scroll(state.motion.scroll_offset(id));
        if view.changed() || redraw {
            view.queue_draw();
        }
    }

    fn focus(&mut self, active: Option<SessionId>) {
        if self.focused == active {
            return;
        }
        let view = active.and_then(|id| self.views.get(&id));
        let editor = active.and_then(|id| self.editors.get(&id));
        if view.is_some_and(|v| v.grab_focus()) || editor.is_some_and(Editor::focus) {
            self.focused = active;
        }
    }
}

fn keep_editors(editors: &mut HashMap<SessionId, Editor>, desk: &Desk) {
    let ws = &desk.workspace;
    editors.retain(|id, _| ws.locate(*id).is_some() && ws.tab_editor(*id).is_some());
    let Some(inst) = ws.active_instance() else {
        return;
    };
    for id in inst.tabs() {
        if let Some(path) = ws.tab_editor(id) {
            editors
                .entry(id)
                .or_insert_with(|| Editor::open(path, desk.strings));
        }
    }
}

fn keep_views(views: &mut HashMap<SessionId, TermView>, desk: &Desk, configure: ConfigureViewFn) {
    views.retain(|id, _| desk.sessions.get(*id).is_some() || desk.workspace.locate(*id).is_some());
    let Some(inst) = desk.workspace.active_instance() else {
        return;
    };
    for id in inst.tabs() {
        if desk.workspace.tab_editor(id).is_some() {
            continue;
        }
        let view = views.entry(id).or_default();
        if view.session().is_none() {
            configure(id, view);
            if view.session().is_some() {
                view.queue_resize();
            }
        }
    }
}

impl Default for PaneViews {
    fn default() -> Self {
        Self::new()
    }
}
