use std::collections::HashMap;

use adw::prelude::*;
use trame::session::SessionId;
use trame::workspace::{Pane, Workspace};

use super::{Leaf, offline};
use crate::gnome::panes::detach;
use crate::gnome::sidebar::weave::{WEAVE_PERIOD, texture};
use crate::gnome::state::WindowState;
use crate::gnome::view::TermView;

impl Leaf {
    pub fn sync(&self, pane: &Pane, views: &HashMap<SessionId, TermView>, state: &WindowState) {
        let view = &self.view;
        self.bar.set_expand_tabs(pane.even);
        self.host.set(host_label(&state.desk.workspace, pane));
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
            self.sync_page(&page, id, state);
        }
        let active = pane.active_tab().and_then(|id| find(view, id));
        if let Some(page) = active.filter(|page| view.selected_page().as_ref() != Some(page)) {
            view.set_selected_page(&page);
        }
    }
}

impl Leaf {
    fn sync_page(&self, page: &adw::TabPage, id: SessionId, state: &WindowState) {
        let title = state.tab_title(id);
        if page.title() != title {
            page.set_title(&title);
        }
        let sessions = &state.desk.sessions;
        if sessions.working(id) {
            let phase = state.motion.phase(WEAVE_PERIOD);
            page.set_icon(texture(TAB_ICON, &self.bar.color(), phase).as_ref());
        } else if page.icon().is_some() {
            page.set_icon(None::<&gtk::gio::Icon>);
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
const HOST_ICON: &str = "web-browser-symbolic";
const HOST_CHARS: i32 = 24;

pub struct HostBadge {
    pub widget: gtk::Box,
    label: gtk::Label,
}

impl HostBadge {
    pub fn new() -> Self {
        let widget = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        widget.set_margin_end(6);
        widget.set_visible(false);
        widget.add_css_class("dim-label");
        let label = gtk::Label::builder()
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(HOST_CHARS)
            .build();
        widget.append(&gtk::Image::from_icon_name(HOST_ICON));
        widget.append(&label);
        Self { widget, label }
    }

    pub fn set(&self, host: Option<String>) {
        self.widget.set_visible(host.is_some());
        if let Some(text) = host.filter(|text| self.label.text() != *text) {
            self.label.set_text(&text);
        }
    }
}

pub fn host_label(workspace: &Workspace, pane: &Pane) -> Option<String> {
    let host = workspace.tab_host(pane.active_tab()?)?;
    Some(host.label())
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
