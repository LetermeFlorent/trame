use std::cell::Cell;
use std::f64::consts::PI;
use std::rc::Rc;

use adw::prelude::*;
use gtk::gdk;
use trame::input::Command;
use trame::log_error;
use trame::workspace::PaneId;

use crate::gnome::actions::pane_menu;
use crate::gnome::shell::command_label;
use crate::gnome::window::WindowCtx;

const NEW_TAB_ICON: &str = "list-add-symbolic";
const SPLIT_SIZE: i32 = 16;
const ICON_GRID: f64 = 16.0;
const ICON_EDGE: f64 = 2.0;
const ICON_CORNER: f64 = 1.5;
const ICON_LINE: f64 = 2.0;

pub fn buttons(ctx: &Rc<WindowCtx>, pane: PaneId) -> gtk::Box {
    let strings = ctx.state.borrow().desk.strings;
    let target = pane.0.to_variant();
    let new_tab = gtk::Button::builder()
        .icon_name(NEW_TAB_ICON)
        .action_name("win.pane-new-tab")
        .action_target(&target)
        .build();
    new_tab.set_tooltip_text(Some(strings.new_tab));
    new_tab.add_css_class("flat");
    let menu = context_menu(&new_tab, &pane_menu(strings, pane));
    let click = gtk::GestureClick::builder()
        .button(gdk::BUTTON_SECONDARY)
        .build();
    click.connect_pressed(move |_, _, x, y| {
        menu.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        menu.popup();
    });
    new_tab.add_controller(click);
    let split = split_button(ctx, pane, strings);
    let split_down = split_down_button(ctx, pane, strings);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    actions.set_valign(gtk::Align::Center);
    actions.append(&new_tab);
    actions.append(&split_down);
    actions.append(&split);
    actions
}

fn split_button(
    ctx: &Rc<WindowCtx>,
    pane: PaneId,
    strings: &trame::locale::Strings,
) -> gtk::Button {
    let split = gtk::Button::builder().child(&split_icon(false)).build();
    let pressed = Rc::new(Cell::new(None));
    let press = gtk::GestureClick::new();
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let seen = Rc::clone(&pressed);
    press.connect_pressed(move |gesture, _, _, _| {
        let shift = gesture
            .current_event_state()
            .contains(gdk::ModifierType::SHIFT_MASK);
        seen.set(Some(shift));
    });
    split.add_controller(press);
    let weak = Rc::downgrade(ctx);
    split.connect_clicked(move |button| {
        let shift = pressed.take().unwrap_or_else(|| shift_held(button));
        let Some(c) = weak.upgrade() else {
            return;
        };
        if c.state.borrow().picture_open {
            return;
        }
        c.state.borrow_mut().desk.focus_pane(pane);
        if let Err(error) = button.activate_action(split_action(shift), None) {
            log_error!("split action failed: {error}");
        }
    });
    split.set_tooltip_text(command_label(strings, Command::SplitRight));
    split.add_css_class("flat");
    split
}

fn split_down_button(
    ctx: &Rc<WindowCtx>,
    pane: PaneId,
    strings: &trame::locale::Strings,
) -> gtk::Button {
    let split = gtk::Button::builder().child(&split_icon(true)).build();
    let weak = Rc::downgrade(ctx);
    split.connect_clicked(move |button| {
        let Some(c) = weak.upgrade() else {
            return;
        };
        if c.state.borrow().picture_open {
            return;
        }
        c.state.borrow_mut().desk.focus_pane(pane);
        if let Err(error) = button.activate_action(split_action(true), None) {
            log_error!("split action failed: {error}");
        }
    });
    split.set_tooltip_text(command_label(strings, Command::SplitDown));
    split.add_css_class("flat");
    split
}

pub(super) fn context_menu(button: &gtk::Button, model: &gtk::gio::Menu) -> gtk::PopoverMenu {
    let menu = gtk::PopoverMenu::from_model(Some(model));
    menu.set_parent(button);
    menu.set_has_arrow(false);
    let child = menu.clone();
    button.connect_destroy(move |_| child.unparent());
    menu
}

fn shift_held(button: &gtk::Button) -> bool {
    let keyboard = button
        .display()
        .default_seat()
        .and_then(|seat| seat.keyboard());
    keyboard.is_some_and(|k| k.modifier_state().contains(gdk::ModifierType::SHIFT_MASK))
}

pub(super) fn split_action(shift: bool) -> &'static str {
    match shift {
        true => "win.split-down",
        false => "win.split-right",
    }
}

pub(super) fn split_icon(stacked: bool) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(SPLIT_SIZE)
        .content_height(SPLIT_SIZE)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .build();
    area.set_draw_func(move |area, cr, width, height| {
        cr.set_source_color(&area.color());
        let unit = f64::from(width.min(height)) / ICON_GRID;
        cr.translate(
            (f64::from(width) - ICON_GRID * unit) / 2.0,
            (f64::from(height) - ICON_GRID * unit) / 2.0,
        );
        cr.scale(unit, unit);
        cr.set_line_width(ICON_LINE);
        let (near, far) = (ICON_EDGE + ICON_CORNER, ICON_GRID - ICON_EDGE - ICON_CORNER);
        cr.new_sub_path();
        cr.arc(far, near, ICON_CORNER, -PI / 2.0, 0.0);
        cr.arc(far, far, ICON_CORNER, 0.0, PI / 2.0);
        cr.arc(near, far, ICON_CORNER, PI / 2.0, PI);
        cr.arc(near, near, ICON_CORNER, PI, 1.5 * PI);
        cr.close_path();
        let (middle, end) = (ICON_GRID / 2.0, ICON_GRID - ICON_EDGE);
        match stacked {
            true => {
                cr.move_to(ICON_EDGE, middle);
                cr.line_to(end, middle);
            }
            false => {
                cr.move_to(middle, ICON_EDGE);
                cr.line_to(middle, end);
            }
        }
        let _ = cr.stroke();
    });
    area
}
