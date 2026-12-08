use winit::event::MouseScrollDelta;

use trame::input::{WheelAction, arrow_keys, wheel_action};
use trame::session::SessionId;
use trame::term::Screen;
use trame::ui::Motion;

use crate::app::running::Running;
use crate::app::running::settings::ListKind;

const WHEEL_LINES: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::running) enum Scroll {
    Pages(isize),
    Top,
    Bottom,
}

impl Running {
    pub(in crate::app::running) fn scroll_active(&mut self, scroll: Scroll) {
        let Some(session) = self.desk.sessions.active(&self.desk.workspace) else {
            return;
        };
        let id = session.id();
        let mut terminal = session.terminal();
        let screen = terminal.screen_mut();
        match scroll {
            Scroll::Pages(pages) => {
                let page = screen.rows().saturating_sub(1).max(1) as isize;
                let smooth = self.desk.preferences.smooth_scroll;
                scroll_history(&mut self.motion, id, screen, pages * page, smooth);
            }
            Scroll::Top => {
                let history = screen.grid().history_len() as isize;
                screen.scroll_display(history);
                self.motion.stop_scroll(id);
            }
            Scroll::Bottom => {
                screen.reset_display();
                self.motion.stop_scroll(id);
            }
        }
    }

    pub(in crate::app::running) fn wheel(&mut self, delta: MouseScrollDelta) {
        let list = self.list_under_pointer(ListKind::Hosts);
        if wheel_blocked(
            self.picture.is_some(),
            self.frame.blocked,
            self.settings.is_some(),
            list.is_some(),
        ) {
            return;
        }
        let lines = match delta {
            MouseScrollDelta::LineDelta(_, y) => y * WHEEL_LINES,
            MouseScrollDelta::PixelDelta(position) => {
                position.y as f32 / self.text.cell_metrics().height
            }
        };
        self.pointer.wheel += lines;
        let whole = self.pointer.wheel.trunc();
        self.pointer.wheel -= whole;
        if let Some(bar) = list {
            return self.scroll_list_to(ListKind::Hosts, bar.scrolled(-(whole as isize)));
        }
        if self.editing.is_none()
            && let Some(bar) = self.list_under_pointer(ListKind::Sidebar)
        {
            return self.scroll_list_to(ListKind::Sidebar, bar.scrolled(-(whole as isize)));
        }
        if self.scroll_files(whole as isize) || self.scroll_document(whole as isize) {
            return;
        }
        if let Some(id) = self.session_under_pointer() {
            self.scroll_session(id, whole as isize);
        }
    }

    fn session_under_pointer(&self) -> Option<SessionId> {
        let point = self.pointer.position?;
        self.frame
            .panes
            .iter()
            .find(|pane| pane.body.contains(point))
            .and_then(|pane| pane.active)
    }

    fn scroll_session(&mut self, id: SessionId, lines: isize) {
        let Some(session) = self.desk.sessions.get(id) else {
            return;
        };
        let mut terminal = session.terminal();
        let modes = terminal.screen().modes();
        match wheel_action(lines, modes) {
            WheelAction::History(lines) => {
                let smooth = self.desk.preferences.smooth_scroll;
                scroll_history(&mut self.motion, id, terminal.screen_mut(), lines, smooth);
                drop(terminal);
                self.window.request_redraw();
            }
            WheelAction::Keys(count, up) => {
                drop(terminal);
                session.write(arrow_keys(count, up, modes));
            }
            WheelAction::Report => {
                let bytes = self.wheel_report(id, lines, modes);
                drop(terminal);
                session.write(bytes);
            }
            WheelAction::Ignore => {}
        }
    }
}

pub(super) fn wheel_blocked(picture: bool, blocked: bool, settings: bool, on_hosts: bool) -> bool {
    picture || (!on_hosts && (blocked || settings))
}

fn scroll_history(
    motion: &mut Motion,
    id: SessionId,
    screen: &mut Screen,
    lines: isize,
    smooth: bool,
) {
    let before = screen.grid().display_offset();
    screen.scroll_display(lines);
    let after = screen.grid().display_offset();
    match smooth {
        true => motion.scroll_by(id, before as f32 - after as f32, screen.rows() as f32),
        false => motion.stop_scroll(id),
    }
}
