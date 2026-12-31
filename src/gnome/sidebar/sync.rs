use trame::ui::frame::SidebarItem;
use trame::workspace::Workspace;

use super::Sidebar;
use super::emblem::Paint;
use super::row::Row;
use crate::gnome::state::WindowState;

pub(super) fn items(ws: &Workspace) -> Vec<SidebarItem> {
    let mut items = Vec::new();
    for inst in &ws.instances {
        items.push(SidebarItem::Instance(inst.id));
        if !inst.folded {
            items.extend(inst.tabs().into_iter().map(SidebarItem::Tab));
        }
    }
    items
}

impl Sidebar {
    pub fn sync(&self, s: &WindowState) {
        let desk = &s.desk;
        let ws = &desk.workspace;
        let items = items(ws);
        let mut rows = self.rows.borrow_mut();
        if rows.iter().map(Row::item).ne(items.iter().copied()) {
            self.rebuild(&mut rows, items);
        }
        for row in rows.iter() {
            self.sync_row(row, s);
        }
        self.select(ws, &rows);
    }

    pub fn is_weaving(&self) -> bool {
        self.rows.borrow().iter().any(|row| row.slot().is_working())
    }

    pub fn weave(&self, step: u32) {
        let rows = self.rows.borrow();
        for slot in rows.iter().map(Row::slot).filter(|slot| slot.is_working()) {
            slot.weave(step);
        }
    }

    fn sync_row(&self, row: &Row, s: &WindowState) {
        let desk = &s.desk;
        match row {
            Row::Instance(row) => {
                if let Some(inst) = desk.workspace.instance(row.id) {
                    row.update(inst, desk);
                    row.paint(inst, desk, &self.swatches);
                }
            }
            Row::Tab(row) => {
                let ws = &desk.workspace;
                let look = (
                    ws.tab_color(row.id),
                    ws.tab_emblem(row.id),
                    desk.theme.appearance,
                );
                row.paint(look, |c| {
                    self.swatches.class_for(&desk.theme, c, Paint::Icon)
                });
                let sessions = &desk.sessions;
                let (working, asks) = (sessions.working(row.id), sessions.needs_answer(row.id));
                let question = sessions.question(row.id);
                row.update(&s.tab_title(row.id), working, asks, question.as_deref());
            }
        }
    }

    fn rebuild(&self, rows: &mut Vec<Row>, items: Vec<SidebarItem>) {
        for row in rows.drain(..) {
            self.list.remove(row.widget());
        }
        for item in items {
            let row = Row::new(item, &self.handler);
            if self.rail.get() {
                row.compact(true);
            }
            self.list.append(row.widget());
            rows.push(row);
        }
    }

    fn select(&self, ws: &Workspace, rows: &[Row]) {
        let instance = ws.instances.get(ws.active).map(|i| i.id);
        let wanted = [
            ws.active_tab()
                .filter(|_| !self.rail.get())
                .map(SidebarItem::Tab),
            instance.map(SidebarItem::Instance),
        ];
        let active = wanted
            .into_iter()
            .flatten()
            .find_map(|item| rows.iter().find(|row| row.item() == item))
            .map(Row::widget);
        if self.list.selected_row().as_ref() != active {
            self.list.select_row(active);
        }
    }
}
