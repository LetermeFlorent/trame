use adw::prelude::*;
use trame::desk::Desk;
use trame::session::SessionId;
use trame::theme::{Appearance, Swatch};
use trame::workspace::Pane;

use crate::gnome::sidebar::{Paint, restyle};
use crate::gnome::tabs::Leaf;

impl Leaf {
    pub(super) fn paint_tabs(&self, shown: &[(adw::TabPage, SessionId)], pane: &Pane, desk: &Desk) {
        let Some(ctx) = self.ctx.upgrade() else {
            return;
        };
        let ws = &desk.workspace;
        let tabs = tab_widgets(self.bar.upcast_ref());
        let current = ws.active_tab().filter(|id| pane.active_tab() == Some(*id));
        let marks = shown
            .iter()
            .map(|&(_, id)| (id, ws.tab_color(id), ws.tab_fill(id)));
        let look = Some((marks.collect(), current, desk.theme.appearance, tabs.len()));
        if *self.painted.borrow() == look {
            return;
        }
        for tab in tabs {
            let page = tab
                .property_value("page")
                .get::<Option<adw::TabPage>>()
                .ok()
                .flatten();
            let id = shown
                .iter()
                .find(|(p, _)| page.as_ref() == Some(p))
                .map(|&(_, id)| id);
            let class = id.and_then(|id| {
                let paint = match (ws.tab_fill(id), Some(id) == current) {
                    (true, _) => Paint::TabFill,
                    (false, true) => Paint::TabTint,
                    (false, false) => Paint::Accent,
                };
                Some(
                    ctx.shell
                        .sidebar
                        .class_for(&desk.theme, ws.tab_color(id)?, paint),
                )
            });
            restyle(&tab, class.as_deref());
        }
        self.painted.replace(look);
    }
}

pub type TabLook = (
    Vec<(SessionId, Option<Swatch>, bool)>,
    Option<SessionId>,
    Appearance,
    usize,
);

fn tab_widgets(root: &gtk::Widget) -> Vec<gtk::Widget> {
    let mut found = Vec::new();
    let mut next = root.first_child();
    while let Some(child) = next {
        if child.css_name() == "tab" && child.find_property("page").is_some() {
            found.push(child.clone());
        } else {
            found.extend(tab_widgets(&child));
        }
        next = child.next_sibling();
    }
    found
}
