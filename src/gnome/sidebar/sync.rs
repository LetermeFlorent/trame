use trame::ui::frame::SidebarItem;
use trame::workspace::Workspace;

use super::Sidebar;
use super::row::Row;
use super::weave::WEAVE_PERIOD;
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
        let phase = s.motion.phase(WEAVE_PERIOD);
        let mut rows = self.rows.borrow_mut();
        if rows.iter().map(Row::item).ne(items.iter().copied()) {
            for row in rows.drain(..) {
                self.list.remove(row.widget());
            }
            for item in items {
                let row = Row::new(item, &self.handler);
                self.list.append(row.widget());
                rows.push(row);
            }
        }
        for row in rows.iter() {
            match row {
                Row::Instance(row) => {
                    if let Some(inst) = ws.instance(row.id) {
                        row.update(inst, desk, &self.swatches, phase);
                    }
                }
                Row::Tab(row) => {
                    row.update(&s.tab_title(row.id), desk.sessions.working(row.id), phase)
                }
            }
        }
        let instance = ws.instances.get(ws.active).map(|i| i.id);
        let wanted = [
            ws.active_tab().map(SidebarItem::Tab),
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
