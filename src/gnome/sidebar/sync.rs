use trame::desk::Desk;

use super::Sidebar;
use super::row::Row;

impl Sidebar {
    pub fn sync(&self, desk: &Desk) {
        let ws = &desk.workspace;
        let mut rows = self.rows.borrow_mut();
        let ids = ws.instances.iter().map(|i| i.id);
        if rows.iter().map(|(id, _)| *id).ne(ids) {
            for (_, row) in rows.drain(..) {
                self.list.remove(&row.widget);
            }
            for inst in &ws.instances {
                let row = Row::new();
                self.list.append(&row.widget);
                rows.push((inst.id, row));
            }
        }
        for ((_, row), inst) in rows.iter().zip(&ws.instances) {
            row.update(inst, desk, &self.swatches);
        }
        let active = rows.get(ws.active).map(|(_, row)| &row.widget);
        if self.list.selected_row().as_ref() != active {
            self.list.select_row(active);
        }
    }
}
