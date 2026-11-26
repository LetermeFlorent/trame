use std::collections::HashMap;

use adw::prelude::*;
use trame::session::SessionId;
use trame::workspace::Pane;

use super::{Leaf, offline};
use crate::gnome::panes::detach;
use crate::gnome::state::WindowState;
use crate::gnome::view::TermView;

impl Leaf {
    pub fn sync(&self, pane: &Pane, views: &HashMap<SessionId, TermView>, state: &WindowState) {
        let view = &self.view;
        if view.is_transferring_page() {
            return;
        }
        let stale =
            pages(view).filter(|page| page_session(page).is_none_or(|id| !pane.tabs.contains(&id)));
        for page in stale.collect::<Vec<_>>() {
            view.close_page(&page);
        }
        for (index, &id) in pane.tabs.iter().enumerate() {
            let Some(page) = find(view, id).or_else(|| views.get(&id).map(|term| add(view, term)))
            else {
                continue;
            };
            let position = index as i32;
            if view.page_position(&page) != position {
                view.reorder_page(&page, position);
            }
            let title = state.tab_title(id);
            if page.title() != title {
                page.set_title(&title);
            }
            let sessions = &state.desk.sessions;
            if page.is_loading() != sessions.working(id) {
                page.set_loading(sessions.working(id));
            }
            if page.needs_attention() != sessions.is_waiting(id) {
                page.set_needs_attention(sessions.is_waiting(id));
            }
            if let Ok(stack) = page.child().downcast::<gtk::Stack>() {
                offline::show(&stack, &self.ctx, id, sessions.offline(id));
            }
        }
        let active = pane.active_tab().and_then(|id| find(view, id));
        if let Some(page) = active.filter(|page| view.selected_page().as_ref() != Some(page)) {
            view.set_selected_page(&page);
        }
    }
}

pub fn page_session(page: &adw::TabPage) -> Option<SessionId> {
    page_term(page)?.session()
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

fn add(view: &adw::TabView, term: &TermView) -> adw::TabPage {
    detach(term.upcast_ref());
    let bin = adw::Bin::new();
    bin.set_child(Some(term));
    let stack = gtk::Stack::new();
    stack.add_named(&bin, Some(offline::TERM));
    view.append(&stack)
}
