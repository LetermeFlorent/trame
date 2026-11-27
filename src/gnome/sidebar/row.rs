use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use trame::desk::Desk;
use trame::theme::{Appearance, Emblem, Swatch};
use trame::ui::frame::SidebarItem;
use trame::ui::motion::DURATION;
use trame::workspace::{Instance, InstanceId};

use super::emblem::{Swatches, show};
use super::tab_row::TabRow;
use super::weave::Slot;

const AVATAR_SIZE: i32 = 24;
const ROW_SPACING: i32 = 12;
const END_SPACING: i32 = 2;
const FOLD_GAP: i32 = 8;
const CHEVRON_SIZE: i32 = 14;
const CHEVRON_VIEW: f64 = 24.0;
const CHEVRON_STROKE: f64 = 2.0;
const CLOSE_ICON: &str = "window-close-symbolic";
const WEAVE_SIZE: i32 = 18;
const COUNT_MARGIN: i32 = 12;

type Look = (Emblem, Option<Swatch>, bool, Appearance);

#[derive(Clone, Copy)]
pub enum RowAction {
    Fold(InstanceId),
    Close(SidebarItem),
    Rename(SidebarItem),
}

pub type Handler = Rc<RefCell<Option<Box<dyn Fn(RowAction)>>>>;

pub enum Row {
    Instance(InstanceRow),
    Tab(TabRow),
}

impl Row {
    pub fn new(item: SidebarItem, handler: &Handler) -> Self {
        match item {
            SidebarItem::Instance(id) => Self::Instance(InstanceRow::new(id, handler)),
            SidebarItem::Tab(id) => Self::Tab(TabRow::new(id, handler)),
        }
    }

    pub fn widget(&self) -> &gtk::ListBoxRow {
        match self {
            Self::Instance(row) => &row.widget,
            Self::Tab(row) => &row.widget,
        }
    }

    pub fn item(&self) -> SidebarItem {
        match self {
            Self::Instance(row) => SidebarItem::Instance(row.id),
            Self::Tab(row) => SidebarItem::Tab(row.id),
        }
    }
}

pub struct InstanceRow {
    pub widget: gtk::ListBoxRow,
    pub id: InstanceId,
    avatar: adw::Avatar,
    slot: Slot,
    name: gtk::Label,
    count: gtk::Label,
    chevron: gtk::DrawingArea,
    folded: Rc<Cell<bool>>,
    look: RefCell<Option<Look>>,
    class: RefCell<Option<String>>,
}

fn fold_button(chevron: &gtk::DrawingArea, id: InstanceId, handler: &Handler) -> gtk::Button {
    let fold = gtk::Button::builder().child(chevron).build();
    fold.add_css_class("flat");
    fold.set_valign(gtk::Align::Center);
    fold.set_margin_end(FOLD_GAP - END_SPACING);
    let on_fold = handler.clone();
    fold.connect_clicked(move |_| emit(&on_fold, RowAction::Fold(id)));
    fold
}

impl InstanceRow {
    fn new(id: InstanceId, handler: &Handler) -> Self {
        let item = SidebarItem::Instance(id);
        let avatar = adw::Avatar::new(AVATAR_SIZE, None, false);
        let name = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        name.add_css_class("heading");
        let count = gtk::Label::new(None);
        count.add_css_class("dim-label");
        let folded = Rc::new(Cell::new(false));
        let chevron = chevron(folded.clone());
        let fold = fold_button(&chevron, id, handler);
        let close = close_button(item, handler);
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, END_SPACING);
        actions.append(&fold);
        actions.append(&close);
        count.set_halign(gtk::Align::End);
        count.set_valign(gtk::Align::Center);
        count.set_margin_end(COUNT_MARGIN);
        count.set_can_target(false);
        let ends = gtk::Overlay::builder().child(&actions).build();
        ends.add_overlay(&count);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, ROW_SPACING);
        let slot = Slot::new(&avatar, WEAVE_SIZE);
        line.append(slot.widget());
        line.append(&name);
        line.append(&ends);
        let widget = gtk::ListBoxRow::builder().child(&line).build();
        wire_row(&widget, actions.upcast_ref(), Some(count.upcast_ref()), item, handler);
        Self {
            widget,
            id,
            avatar,
            slot,
            name,
            count,
            chevron,
            folded,
            look: RefCell::new(None),
            class: RefCell::new(None),
        }
    }

    pub fn update(&self, inst: &Instance, desk: &Desk, swatches: &Swatches, phase: f32) {
        let name = inst.shown_name(desk.strings.instance_name);
        if self.name.text().as_str() != &*name {
            self.name.set_text(&name);
            self.avatar.set_text(Some(&name));
            self.look.replace(None);
        }
        let count = inst.tab_count().to_string();
        if self.count.text() != count {
            self.count.set_text(&count);
        }
        if self.folded.replace(inst.folded) != inst.folded {
            self.chevron.queue_draw();
        }
        let working = inst.tabs().into_iter().any(|id| desk.sessions.working(id));
        self.slot.update(working, phase);
        let image = matches!(inst.emblem, Emblem::Image(id) if desk.icons.pixels(id).is_some());
        let look = Some((inst.emblem, inst.color, image, desk.theme.appearance));
        if *self.look.borrow() != look {
            show(&self.avatar, inst.emblem, &desk.icons);
            self.paint(inst.color.map(|c| swatches.class_for(&desk.theme, c)));
            self.look.replace(look);
        }
    }

    fn paint(&self, class: Option<String>) {
        if let Some(old) = self.class.take() {
            self.avatar.remove_css_class(&old);
        }
        if let Some(new) = &class {
            self.avatar.add_css_class(new);
        }
        self.class.replace(class);
    }
}

pub(super) fn emit(handler: &Handler, action: RowAction) {
    let handler = handler.clone();
    glib::idle_add_local_once(move || {
        if let Some(run) = handler.borrow().as_ref() {
            run(action);
        }
    });
}

pub(super) fn close_button(item: SidebarItem, handler: &Handler) -> gtk::Button {
    let close = gtk::Button::from_icon_name(CLOSE_ICON);
    close.add_css_class("flat");
    close.set_valign(gtk::Align::Center);
    let handler = handler.clone();
    close.connect_clicked(move |_| emit(&handler, RowAction::Close(item)));
    close
}

pub(super) fn wire_row(
    widget: &gtk::ListBoxRow,
    actions: &gtk::Widget,
    count: Option<&gtk::Widget>,
    item: SidebarItem,
    handler: &Handler,
) {
    actions.set_opacity(0.0);
    actions.set_can_target(false);
    let hover = gtk::EventControllerMotion::new();
    let fade = Fade::default();
    let pair = (actions.clone(), count.cloned());
    let (shown, shown_fade) = (pair.clone(), fade.clone());
    hover.connect_enter(move |_, _, _| reveal(&shown, &shown_fade, true));
    hover.connect_leave(move |_| reveal(&pair, &fade, false));
    widget.add_controller(hover);
    let click = gtk::GestureClick::new();
    let handler = handler.clone();
    click.connect_pressed(move |_, presses, _, _| {
        if presses == 2 {
            emit(&handler, RowAction::Rename(item));
        }
    });
    widget.add_controller(click);
}

type Fade = Rc<RefCell<Option<adw::TimedAnimation>>>;

fn reveal((actions, count): &(gtk::Widget, Option<gtk::Widget>), fade: &Fade, shown: bool) {
    actions.set_can_target(shown);
    let weak = actions.downgrade();
    let count = count.as_ref().map(|c| c.downgrade());
    let target = adw::CallbackAnimationTarget::new(move |value| {
        if let Some(actions) = weak.upgrade() {
            actions.set_opacity(value);
        }
        if let Some(count) = count.as_ref().and_then(|c| c.upgrade()) {
            count.set_opacity(1.0 - value);
        }
    });
    let to = if shown { 1.0 } else { 0.0 };
    let animation = adw::TimedAnimation::new(
        actions,
        actions.opacity(),
        to,
        DURATION.as_millis() as u32,
        target,
    );
    animation.set_easing(adw::Easing::EaseOutCubic);
    animation.play();
    fade.replace(Some(animation));
}

fn chevron(folded: Rc<Cell<bool>>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(CHEVRON_SIZE)
        .content_height(CHEVRON_SIZE)
        .build();
    area.set_draw_func(move |area, cr, width, height| {
        let color = area.color();
        let side = f64::from(width.min(height)) / CHEVRON_VIEW;
        cr.scale(side, side);
        cr.set_source_rgba(
            f64::from(color.red()),
            f64::from(color.green()),
            f64::from(color.blue()),
            f64::from(color.alpha()),
        );
        cr.set_line_width(CHEVRON_STROKE);
        cr.set_line_cap(gtk::cairo::LineCap::Round);
        cr.set_line_join(gtk::cairo::LineJoin::Round);
        let points = match folded.get() {
            true => [(9.0, 18.0), (15.0, 12.0), (9.0, 6.0)],
            false => [(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)],
        };
        cr.move_to(points[0].0, points[0].1);
        cr.line_to(points[1].0, points[1].1);
        cr.line_to(points[2].0, points[2].1);
        let _ = cr.stroke();
    });
    area
}
