mod badge;
mod paint;

use std::collections::HashMap;

use adw::prelude::*;
use trame::session::SessionId;
use trame::workspace::Pane;

use super::{Leaf, offline};
use crate::gnome::editor::Editor;
use crate::gnome::panes::detach;
use crate::gnome::sidebar::weave::woven;
use crate::gnome::state::WindowState;
use crate::gnome::view::TermView;
pub use badge::{HostBadge, host_label};
pub use paint::TabLook;

pub type Bodies<'a> = (
    &'a HashMap<SessionId, TermView>,
    &'a HashMap<SessionId, Editor>,
);

impl Leaf {
    pub fn sync(&self, pane: &Pane, (views, editors): Bodies, state: &WindowState) {
        let view = &self.view;
        self.bar.set_expand_tabs(pane.even);
        self.host.set(host_label(&state.desk.workspace, pane));
        if view.is_transferring_page() {
            return;
        }
        let stale = pages(view).filter(|page| {
            page_session(page).is_none_or(|id| {
                let bound = views.get(&id).filter(|term| term.session().is_some());
                !pane.tabs.contains(&id)
                    || bound.is_some_and(|term| page_term(page).as_ref() != Some(term))
            })
        });
        for page in stale.collect::<Vec<_>>() {
            view.close_page(&page);
        }
        let mut shown = Vec::new();
        for (index, &id) in pane.tabs.iter().enumerate() {
            let body = |id| match editors.get(&id) {
                Some(editor) => Some(add(view, &editor.widget, id)),
                None => views.get(&id).map(|term| add(view, term, id)),
            };
            let Some(page) = find(view, id).or_else(|| body(id)) else {
                continue;
            };
            shown.push((page.clone(), id));
            let position = index as i32;
            if view.page_position(&page) != position {
                view.reorder_page(&page, position);
            }
            self.sync_page(&page, id, state);
        }
        let active = pane.active_tab().and_then(|id| find(view, id));
        if let Some(page) = active.filter(|page| view.selected_page().as_ref() != Some(page)) {
            view.set_selected_page(&page);
        }
        self.paint_tabs(&shown, pane, &state.desk);
    }
}

impl Leaf {
    pub fn is_weaving(&self) -> bool {
        pages(&self.view).any(|page| page.icon().is_some())
    }

    pub fn weave(&self, step: u32) {
        let texture = self.woven(step);
        for page in pages(&self.view).filter(|page| page.icon().is_some()) {
            page.set_icon(texture.as_ref());
        }
    }

    fn woven(&self, step: u32) -> Option<gtk::gdk::MemoryTexture> {
        woven(TAB_ICON * self.bar.scale_factor(), &self.bar.color(), step)
    }

    fn sync_page(&self, page: &adw::TabPage, id: SessionId, state: &WindowState) {
        let title = state.tab_title(id);
        if page.title() != title {
            page.set_title(&title);
        }
        let sessions = &state.desk.sessions;
        let working = sessions.working(id);
        if working != page.icon().is_some() {
            page.set_icon(self.woven(0).filter(|_| working).as_ref());
        }
        if page.needs_attention() != sessions.is_waiting(id) {
            page.set_needs_attention(sessions.is_waiting(id));
        }
        if let Ok(stack) = page.child().downcast::<gtk::Stack>() {
            offline::show(&stack, &self.ctx, id, sessions.offline(id));
        }
    }
}

const TAB_ICON: i32 = 16;
pub fn page_session(page: &adw::TabPage) -> Option<SessionId> {
    page.child().widget_name().parse().ok().map(SessionId)
}

pub fn page_term(page: &adw::TabPage) -> Option<TermView> {
    let stack = page.child().downcast::<gtk::Stack>().ok()?;
    let bin = stack
        .child_by_name(offline::TERM)?
        .downcast::<adw::Bin>()
        .ok()?;
    bin.child()?.downcast::<TermView>().ok()
}

fn pages(view: &adw::TabView) -> impl Iterator<Item = adw::TabPage> + '_ {
    (0..view.n_pages()).map(|index| view.nth_page(index))
}

fn find(view: &adw::TabView, id: SessionId) -> Option<adw::TabPage> {
    pages(view).find(|page| page_session(page) == Some(id))
}

pub(super) fn add(
    view: &adw::TabView,
    body: &impl IsA<gtk::Widget>,
    id: SessionId,
) -> adw::TabPage {
    detach(body.upcast_ref());
    let bin = adw::Bin::new();
    bin.set_child(Some(body));
    let stack = gtk::Stack::new();
    stack.set_widget_name(&id.0.to_string());
    stack.add_named(&bin, Some(offline::TERM));
    view.append(&stack)
}
