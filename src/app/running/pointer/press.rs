use std::time::Instant;

use trame::desk::Closing;
use trame::input::Command;
use trame::log_error;
use trame::ui::Hit;
use trame::ui::frame::{BarPart, SidebarItem};
use trame::workspace::PaneId;

use crate::app::running::Running;
use crate::app::running::settings::ListKind;
use crate::app::window;

impl Running {
    pub(super) fn press(&mut self, exiting: bool, hit: Option<Hit>) {
        let Some(hit) = hit else {
            return;
        };
        let previous = self.pointer.last_click.replace((Instant::now(), hit));
        let double =
            previous.is_some_and(|(at, last)| last == hit && at.elapsed() < super::MULTI_CLICK);
        if double && self.double_press(exiting, hit) {
            self.pointer.last_click = None;
            return;
        }
        match hit {
            Hit::Resize(edge) => {
                let direction = window::resize_direction(edge);
                return report(self.window.drag_resize_window(direction), "resize");
            }
            Hit::TitleBar => return report(self.window.drag_window(), "move"),
            Hit::Backdrop if self.settings.is_some() => return self.toggle_settings(),
            Hit::Tab(_, id) | Hit::Row(SidebarItem::Tab(id)) => {
                self.desk.workspace.activate_tab(id)
            }
            Hit::Row(SidebarItem::Instance(instance)) | Hit::RailInstance(instance) => {
                self.desk.activate_instance(instance)
            }
            Hit::Terminal(pane) => {
                self.desk.focus_pane(pane);
                if let Some(point) = self.pointer.position {
                    self.press_document(point);
                }
            }
            Hit::TabBar(pane) => self.desk.focus_pane(pane),
            _ => {}
        }
        self.drag_pressed(hit);
        self.pointer.pressed = Some(hit);
        self.view.pressed = Some(hit);
        self.changed();
    }

    fn double_press(&mut self, exiting: bool, hit: Hit) -> bool {
        match hit {
            Hit::TitleBar => self.toggle_maximized(),
            Hit::Tab(_, tab) if self.primary_held() => self.desk.workspace.toggle_even_tabs(tab),
            Hit::TabBar(pane) => {
                self.desk.focus_pane(pane);
                self.command(exiting, Command::NewTab);
            }
            _ => return self.open_editor(hit),
        }
        true
    }

    pub(super) fn release(&mut self, exiting: bool, hit: Option<Hit>) {
        self.view.pressed = None;
        self.pointer.document = None;
        let pressed = self.pointer.pressed.take();
        if self.drag_released() {
            self.changed();
            return;
        }
        if let Some(pressed) = pressed.filter(|pressed| hit == Some(*pressed)) {
            self.click(exiting, pressed);
        }
        self.changed();
    }

    fn click(&mut self, exiting: bool, hit: Hit) {
        match hit {
            Hit::SidebarToggle => self.command(exiting, Command::ToggleSidebar),
            Hit::FilesToggle => self.toggle_files(),
            Hit::FilesPick => self.pick_tree_folder(),
            Hit::FileRow(index) => self.file_row(index),
            Hit::DocumentMode(pane) => self.toggle_document(pane),
            Hit::Minimize => self.window.set_minimized(true),
            Hit::Maximize => self.toggle_maximized(),
            Hit::Close => self.ask_close(Closing::Window),
            Hit::NewInstance => self.command(exiting, Command::NewInstance),
            Hit::Settings => self.toggle_settings(),
            Hit::Update => self.ask_close(Closing::Update),
            Hit::About => self.ask_close(Closing::About),
            Hit::NewWindow => self.open_new_window(),
            Hit::Setting(control) => self.apply_setting(control),
            Hit::List(control) => self.list_control(control),
            Hit::SidebarBar(BarPart::Track) => self.page_list(ListKind::Sidebar),
            Hit::FormField(field) => self.focus_form(field),
            Hit::FormButton(action) => self.form_action(action),
            Hit::Disconnect(tab) => {
                let effects = self.desk.disconnect(tab);
                self.apply(effects);
            }
            Hit::RowClose(SidebarItem::Instance(id)) => self.ask_close(Closing::Instance(id)),
            Hit::RowClose(SidebarItem::Tab(id)) | Hit::TabClose(_, id) => {
                let effects = self.desk.close_tab(exiting, id);
                self.apply(effects);
            }
            Hit::RowFold(id) => self.desk.workspace.toggle_folded(id),
            Hit::NewTab(pane) => self.open_adding_menu(exiting, pane),
            Hit::Split(pane) => {
                let shift = self.modifiers.shift_key();
                self.split_pane(exiting, pane, shift);
            }
            Hit::SplitDown(pane) => self.split_pane(exiting, pane, true),
            _ => {}
        }
    }

    fn split_pane(&mut self, exiting: bool, pane: PaneId, down: bool) {
        self.desk.focus_pane(pane);
        let command = match down {
            true => Command::SplitDown,
            false => Command::SplitRight,
        };
        self.command(exiting, command);
    }

    pub(super) fn middle_click(&mut self, exiting: bool, hit: Option<Hit>) {
        if self.picture.is_some() {
            return;
        }
        if let Some(Hit::Tab(_, id) | Hit::Row(SidebarItem::Tab(id))) = hit {
            let effects = self.desk.close_tab(exiting, id);
            self.apply(effects);
        }
    }

    fn toggle_maximized(&mut self) {
        self.window.set_maximized(!self.window.is_maximized());
    }
}

fn report(result: Result<(), winit::error::ExternalError>, action: &str) {
    if let Err(error) = result {
        log_error!("the window could not {action}: {error}");
    }
}
