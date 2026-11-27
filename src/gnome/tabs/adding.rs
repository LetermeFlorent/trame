use std::f64::consts::PI;
use std::rc::Rc;

use adw::prelude::*;
use trame::input::Command;
use trame::workspace::PaneId;

use crate::gnome::actions::pane_menu;
use crate::gnome::shell::command_label;
use crate::gnome::window::WindowCtx;

const NEW_TAB_ICON: &str = "list-add-symbolic";
const SPLIT_SIZE: i32 = 16;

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
    let menu = gtk::PopoverMenu::from_model(Some(&pane_menu(strings, pane)));
    menu.set_parent(&new_tab);
    menu.set_has_arrow(false);
    let click = gtk::GestureClick::builder().button(3).build();
    click.connect_pressed(move |_, _, x, y| {
        menu.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        menu.popup();
    });
    new_tab.add_controller(click);
    let split = gtk::Button::builder()
        .child(&columns_icon())
        .action_name("win.pane-split-right")
        .action_target(&target)
        .build();
    split.set_tooltip_text(command_label(strings, Command::SplitRight));
    split.add_css_class("flat");
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    actions.append(&new_tab);
    actions.append(&split);
    actions
}

fn columns_icon() -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(SPLIT_SIZE)
        .content_height(SPLIT_SIZE)
        .build();
    area.set_draw_func(|area, cr, width, height| {
        let color = area.color();
        cr.set_source_rgba(
            color.red().into(),
            color.green().into(),
            color.blue().into(),
            color.alpha().into(),
        );
        let unit = f64::from(width.min(height)) / 24.0;
        cr.translate(
            (f64::from(width) - 24.0 * unit) / 2.0,
            (f64::from(height) - 24.0 * unit) / 2.0,
        );
        cr.scale(unit, unit);
        cr.set_line_width(2.0);
        cr.new_sub_path();
        cr.arc(19.0, 5.0, 2.0, -PI / 2.0, 0.0);
        cr.arc(19.0, 19.0, 2.0, 0.0, PI / 2.0);
        cr.arc(5.0, 19.0, 2.0, PI / 2.0, PI);
        cr.arc(5.0, 5.0, 2.0, PI, 1.5 * PI);
        cr.close_path();
        cr.move_to(12.0, 3.0);
        cr.line_to(12.0, 21.0);
        let _ = cr.stroke();
    });
    area
}
