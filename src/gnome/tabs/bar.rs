use std::rc::Rc;

use adw::prelude::*;
use gtk::gdk;
use trame::log_error;
use trame::ui::frame::{EditTarget, MenuEntry};
use trame::workspace::PaneId;

use super::pages::page_session;
use crate::gnome::dialogs;
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::commit;

const NEW_TAB: &str = "win.pane-new-tab";

#[derive(PartialEq)]
enum Spot {
    Tab,
    Control,
    Bar,
}

fn spot(bar: &gtk::Widget, x: f64, y: f64) -> Spot {
    let mut node = bar.pick(x, y, gtk::PickFlags::DEFAULT);
    while let Some(widget) = node {
        if &widget == bar {
            break;
        }
        if widget.type_().name() == "AdwTab" {
            return Spot::Tab;
        }
        if widget.is::<gtk::Button>() {
            return Spot::Control;
        }
        node = widget.parent();
    }
    Spot::Bar
}

pub(super) fn wire_bar(ctx: &Rc<WindowCtx>, bar: &adw::TabBar, view: &adw::TabView, pane: PaneId) {
    let click = gtk::GestureClick::builder()
        .button(gdk::BUTTON_PRIMARY)
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    let weak = Rc::downgrade(ctx);
    let view = view.clone();
    click.connect_pressed(move |gesture, presses, x, y| {
        let (Some(c), Some(bar)) = (weak.upgrade(), gesture.widget()) else {
            return;
        };
        let control = gesture
            .current_event_state()
            .contains(gdk::ModifierType::CONTROL_MASK);
        match (spot(&bar, x, y), control, presses) {
            (Spot::Tab, true, _) => even_tabs(&c, pane),
            (Spot::Tab, false, 2) => rename_selected(&c, &view),
            (Spot::Bar, false, 2) => new_tab(&c, pane),
            _ => {}
        }
    });
    bar.add_controller(click);
}

fn even_tabs(c: &Rc<WindowCtx>, pane: PaneId) {
    commit(c, |s| {
        let instance = s.desk.workspace.active_instance();
        let first = instance.and_then(|i| i.panes.get(&pane)?.tabs.first().copied());
        if let Some(tab) = first {
            s.desk.workspace.toggle_even_tabs(tab);
        }
    });
}

fn rename_selected(c: &Rc<WindowCtx>, view: &adw::TabView) {
    if let Some(id) = view.selected_page().as_ref().and_then(page_session) {
        dialogs::open(c, EditTarget::Tab(id), MenuEntry::Rename);
    }
}

fn new_tab(c: &WindowCtx, pane: PaneId) {
    let target = pane.0.to_variant();
    let opened = WidgetExt::activate_action(&c.window, NEW_TAB, Some(&target));
    if let Err(error) = opened {
        log_error!("new tab action failed: {error}");
    }
}
