use gtk::gdk;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use trame::input::{MouseAction, MouseButton};

use super::hits::inspect_hover;
use super::mouse::{cell_under, send_mouse};
use super::pointer::{apply_cursor, update_pointer};
use crate::gnome::view::imp::PointerState;
use crate::gnome::view::{TermView, hover, live};

const CURSOR_POINTER: &str = "pointer";
const CURSOR_TEXT: &str = "text";

pub fn motion_controller(view: &TermView) -> gtk::EventControllerMotion {
    let motion = gtk::EventControllerMotion::new();
    let entered = view.downgrade();
    motion.connect_enter(move |ctrl, x, y| {
        if let Some(view) = entered.upgrade() {
            update_pointer(
                &view,
                Some((x as f32, y as f32)),
                ctrl.current_event_state(),
            );
            refresh_hover(&view);
        }
    });
    let moved = view.downgrade();
    motion.connect_motion(move |ctrl, x, y| {
        if let Some(view) = moved.upgrade() {
            on_motion(&view, x as f32, y as f32, ctrl.current_event_state());
        }
    });
    let left = view.downgrade();
    motion.connect_leave(move |_| {
        if let Some(view) = left.upgrade() {
            leave_view(&view);
        }
    });
    motion
}

#[derive(Debug, PartialEq)]
enum MotionStep {
    Extend((usize, usize)),
    Report(Option<MouseButton>, (usize, usize)),
    Hover,
}

fn motion_step(cur: &PointerState, cell: (usize, usize), hover_reports: bool) -> MotionStep {
    if cur.last_cell == Some(cell) {
        MotionStep::Hover
    } else if cur.dragging {
        MotionStep::Extend(cell)
    } else if cur.reported_button.is_some() || hover_reports {
        MotionStep::Report(cur.reported_button, cell)
    } else {
        MotionStep::Hover
    }
}

fn on_motion(view: &TermView, x: f32, y: f32, state: gdk::ModifierType) {
    update_pointer(view, Some((x, y)), state);
    let mut cur = view.imp().pointer.get();
    let Some(cell) = cell_under(view, (x, y)) else {
        return refresh_hover(view);
    };
    let step = motion_step(&cur, cell, !cur.shift && !view.picture_open());
    if step != MotionStep::Hover {
        cur.last_cell = Some(cell);
        view.imp().pointer.set(cur);
    }
    match step {
        MotionStep::Extend(cell) => {
            live::with_terminal(view, |_, t, _| {
                t.screen_mut().extend_selection(cell.0, cell.1)
            });
            view.queue_draw();
        }
        MotionStep::Report(held, cell) => {
            send_mouse(view, MouseAction::Motion, held, cell);
            if held.is_none() {
                refresh_hover(view);
            }
        }
        MotionStep::Hover => refresh_hover(view),
    }
}

fn left(cur: PointerState) -> PointerState {
    let held = cur.dragging || cur.reported_button.is_some();
    PointerState {
        position: None,
        last_cell: cur.last_cell.filter(|_| held),
        ..cur
    }
}

fn leave_view(view: &TermView) {
    view.imp().pointer.set(left(view.imp().pointer.get()));
    hover::clear_hover(view);
    apply_cursor(view, CURSOR_TEXT);
}

pub fn sync_key_mods(view: &TermView, keyval: gdk::Key, state: gdk::ModifierType, down: bool) {
    let mut cur = view.imp().pointer.get();
    let is_ctrl = matches!(keyval, gdk::Key::Control_L | gdk::Key::Control_R);
    let is_shift = matches!(keyval, gdk::Key::Shift_L | gdk::Key::Shift_R);
    let is_alt = matches!(keyval, gdk::Key::Alt_L | gdk::Key::Alt_R);
    cur.ctrl = if is_ctrl {
        down
    } else {
        state.contains(gdk::ModifierType::CONTROL_MASK)
    };
    cur.shift = if is_shift {
        down
    } else {
        state.contains(gdk::ModifierType::SHIFT_MASK)
    };
    cur.alt = if is_alt {
        down
    } else {
        state.contains(gdk::ModifierType::ALT_MASK)
    };
    view.imp().pointer.set(cur);
    refresh_hover(view);
}

pub fn clear_mods(view: &TermView) {
    let mut cur = view.imp().pointer.get();
    cur.ctrl = false;
    cur.shift = false;
    cur.alt = false;
    view.imp().pointer.set(cur);
    apply_cursor(view, CURSOR_TEXT);
}

pub fn refresh_hover(view: &TermView) {
    let cur = view.imp().pointer.get();
    if view.picture_open() || cur.position.is_none() {
        hover::clear_hover(view);
        apply_cursor(view, CURSOR_TEXT);
        return;
    }
    let (clickable, preview) =
        inspect_hover(view, cur.position.unwrap_or_default(), cur.ctrl, cur.shift);
    apply_cursor(
        view,
        if clickable {
            CURSOR_POINTER
        } else {
            CURSOR_TEXT
        },
    );
    match preview {
        Some((path, anchor)) => hover::set_hover(view, path, anchor),
        None => hover::clear_hover(view),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_extends_drags_reports_held_and_any_motion_once_per_cell() {
        let drag = PointerState {
            dragging: true,
            last_cell: Some((0, 0)),
            ..PointerState::default()
        };
        assert_eq!(
            motion_step(&drag, (30, 99), false),
            MotionStep::Extend((30, 99))
        );
        assert_eq!(motion_step(&drag, (0, 0), false), MotionStep::Hover);
        let held = PointerState {
            reported_button: Some(MouseButton::Left),
            ..PointerState::default()
        };
        assert_eq!(
            motion_step(&held, (1, 2), false),
            MotionStep::Report(Some(MouseButton::Left), (1, 2))
        );
        let idle = PointerState::default();
        assert_eq!(
            motion_step(&idle, (1, 2), true),
            MotionStep::Report(None, (1, 2))
        );
        assert_eq!(motion_step(&idle, (1, 2), false), MotionStep::Hover);
    }

    #[test]
    fn leaving_forgets_the_hover_cell_but_not_a_held_one() {
        let hovered = PointerState {
            last_cell: Some((3, 4)),
            position: Some((1.0, 1.0)),
            ..PointerState::default()
        };
        let gone = left(hovered);
        assert_eq!((gone.position, gone.last_cell), (None, None));
        let held = PointerState {
            reported_button: Some(MouseButton::Left),
            ..hovered
        };
        assert_eq!(left(held).last_cell, Some((3, 4)));
        let drag = PointerState {
            dragging: true,
            ..hovered
        };
        assert_eq!(left(drag).last_cell, Some((3, 4)));
    }
}
