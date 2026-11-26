use std::iter::once;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio};
use trame::desk::Edit;
use trame::theme::{Rgba, Swatch};
use trame::ui::frame::EditTarget;

use super::{chip, commit, grid, heading, icon_button, section, sheet, then_close};
use crate::gnome::window::WindowCtx;

const RED_SHIFT: u32 = 16;
const GREEN_SHIFT: u32 = 8;

pub fn open(ctx: &Rc<WindowCtx>, target: EditTarget) {
    let state = ctx.state.borrow();
    let strings = state.desk.strings;
    let selected = state.desk.color_of(target);
    let page = adw::PreferencesPage::new();
    let flow = grid();
    section(&page, &[flow.upcast_ref()]);
    let fill = adw::SwitchRow::builder()
        .title(strings.colored_background)
        .active(state.desk.fill_of(target))
        .build();
    section(&page, &[fill.upcast_ref()]);
    let mine = adw::PreferencesGroup::builder()
        .title(heading(strings.my_colors))
        .build();
    page.add(&mine);
    let dialog = sheet(strings.change_color, &page);
    for swatch in once(None).chain(Swatch::ALL.map(Some)) {
        let tip = swatch.map_or(strings.remove.to_owned(), String::from);
        let button = chip(&state.desk.theme, swatch, swatch == selected, &tip);
        let pick = swatch_action(ctx, &dialog, target, swatch);
        button.connect_clicked(move |_| pick());
        flow.append(&button);
    }
    wire_fill(ctx, &fill, target);
    let add = icon_button("list-add-symbolic", strings.new_color);
    let shown = selected.map_or(state.desk.theme.accent, |c| state.desk.theme.swatch(c));
    let choose = custom_color_action(ctx, &dialog, target, None, shown);
    add.connect_clicked(move |_| choose());
    mine.set_header_suffix(Some(&add));
    let customs = state.desk.preferences.custom_colors.clone();
    drop(state);
    for (slot, color) in customs.into_iter().enumerate() {
        mine.add(&custom_row(ctx, &dialog, target, slot, color));
    }
    dialog.present(Some(&ctx.window));
}

fn wire_fill(ctx: &Rc<WindowCtx>, fill: &adw::SwitchRow, target: EditTarget) {
    let weak = Rc::downgrade(ctx);
    fill.connect_active_notify(move |row| {
        if let Some(c) = weak.upgrade() {
            commit(&c, |s| s.edit(target, Edit::Fill(row.is_active())));
        }
    });
}

fn custom_row(
    ctx: &Rc<WindowCtx>,
    dialog: &adw::Dialog,
    target: EditTarget,
    slot: usize,
    color: Swatch,
) -> adw::ActionRow {
    let state = ctx.state.borrow();
    let (strings, theme) = (state.desk.strings, &state.desk.theme);
    let name = String::from(color);
    let row = adw::ActionRow::builder()
        .title(&name)
        .activatable(true)
        .build();
    let selected = state.desk.color_of(target) == Some(color);
    row.add_prefix(&chip(theme, Some(color), selected, &name));
    let pick = swatch_action(ctx, dialog, target, Some(color));
    row.connect_activated(move |_| pick());
    let edit = icon_button("document-edit-symbolic", strings.edit_color);
    let choose = custom_color_action(ctx, dialog, target, Some(slot), theme.swatch(color));
    edit.connect_clicked(move |_| choose());
    let forget = icon_button("user-trash-symbolic", strings.remove);
    let (weak, gone) = (Rc::downgrade(ctx), dialog.clone());
    forget.connect_clicked(move |_| {
        let Some(c) = weak.upgrade() else { return };
        gone.close();
        commit(&c, |s| {
            let effects = s.desk.forget_custom_color(slot);
            s.apply(effects);
            s.relayout();
        });
        open(&c, target);
    });
    row.add_suffix(&edit);
    row.add_suffix(&forget);
    row
}

fn swatch_action(
    ctx: &Rc<WindowCtx>,
    dialog: &adw::Dialog,
    target: EditTarget,
    swatch: Option<Swatch>,
) -> impl Fn() + 'static {
    then_close(ctx, dialog, move |c| {
        commit(c, |s| s.edit(target, Edit::Color(swatch)));
    })
}

fn custom_color_action(
    ctx: &Rc<WindowCtx>,
    dialog: &adw::Dialog,
    target: EditTarget,
    slot: Option<usize>,
    shown: Rgba,
) -> impl Fn() + 'static {
    let (weak, dialog) = (Rc::downgrade(ctx), dialog.clone());
    let strings = ctx.state.borrow().desk.strings;
    let title = slot.map_or(strings.new_color, |_| strings.edit_color);
    move || {
        let Some(c) = weak.upgrade() else { return };
        dialog.close();
        let colors = gtk::ColorDialog::builder()
            .title(title)
            .with_alpha(false)
            .modal(true)
            .build();
        let [r, g, b] = shown.to_rgb8();
        let start = gdk::RGBA::parse(format!("rgb({r},{g},{b})")).ok();
        let weak = Rc::downgrade(&c);
        colors.choose_rgba(
            Some(&c.window),
            start.as_ref(),
            gio::Cancellable::NONE,
            move |chosen| {
                if let (Some(c), Ok(rgba)) = (weak.upgrade(), chosen) {
                    let color = Swatch::custom(rgb_of(&rgba));
                    commit(&c, |s| s.edit(target, Edit::CustomColor { slot, color }));
                }
            },
        );
    }
}

pub fn rgb_of(rgba: &gdk::RGBA) -> u32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * f32::from(u8::MAX)).round() as u32;
    byte(rgba.red()) << RED_SHIFT | byte(rgba.green()) << GREEN_SHIFT | byte(rgba.blue())
}
