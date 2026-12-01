use std::rc::Rc;

use adw::prelude::*;
use trame::display::{Density, MAX_TERMINAL_FONT_SIZE, MIN_TERMINAL_FONT_SIZE, PanelSide};
use trame::locale::{LanguageChoice, Strings};
use trame::log_error;
use trame::preferences::{MAX_INTERFACE_SIZE, MIN_INTERFACE_SIZE, Preferences};
use trame::ui::frame::SettingControl;

use super::rows::{Flag, Read, RowSync, Write, spin, switch, toggle};
use super::{group, page};
use crate::app::explorer::{menu_installed, set_menu};

pub fn display(rows: &Rc<RowSync>, strings: &'static Strings) -> adw::PreferencesPage {
    let languages = LanguageChoice::ALL.map(LanguageChoice::label);
    let sides = sides(strings);
    let densities = Density::ALL.map(|density| match density {
        Density::Compact => strings.compact,
        Density::Spacious => strings.spacious,
    });
    let smooth = SettingControl::SmoothScroll;
    let mut list = vec![
        combo(
            rows,
            strings.language,
            &languages,
            (read_language, write_language),
        )
        .upcast(),
        combo(rows, strings.panel_side, &sides, (read_side, write_side)).upcast(),
        combo(
            rows,
            strings.spacing,
            &densities,
            (read_density, write_density),
        )
        .upcast(),
        switch(rows, strings.smooth_scroll, smooth, |p| {
            [p.smooth_scroll, true]
        })
        .upcast(),
    ];
    list.splice(0..0, size_rows(rows, strings));
    let groups = [group(None, &list)];
    page(
        "display",
        (strings.display, "preferences-desktop-display-symbolic"),
        &groups,
    )
}

fn size_rows(rows: &Rc<RowSync>, strings: &'static Strings) -> [gtk::Widget; 2] {
    let (sizes, interface) = ranges();
    [
        spin(rows, strings.text_size, sizes, (read_font, write_font)).upcast(),
        spin(
            rows,
            strings.interface_size,
            interface,
            (read_interface, write_interface),
        )
        .upcast(),
    ]
}

fn ranges() -> ((f64, f64, f64), (f64, f64, f64)) {
    let sizes = (
        f64::from(MIN_TERMINAL_FONT_SIZE),
        f64::from(MAX_TERMINAL_FONT_SIZE),
        1.0,
    );
    let interface = (
        f64::from(MIN_INTERFACE_SIZE),
        f64::from(MAX_INTERFACE_SIZE),
        10.0,
    );
    (sizes, interface)
}

fn sides(strings: &'static Strings) -> [&'static str; 2] {
    PanelSide::ALL.map(|side| match side {
        PanelSide::Left => strings.left,
        PanelSide::Right => strings.right,
    })
}

pub fn system(rows: &Rc<RowSync>, strings: &'static Strings) -> adw::PreferencesPage {
    let flags: [Flag; 4] = [
        (strings.efficiency_mode, SettingControl::Efficiency, |p| {
            [p.efficiency, true]
        }),
        (
            strings.rest_hidden_tabs,
            SettingControl::RestHiddenTabs,
            |p| [p.rest_hidden_tabs, p.efficiency],
        ),
        (
            strings.program_clipboard,
            SettingControl::ProgramClipboard,
            |p| [p.program_clipboard, true],
        ),
        (
            strings.update_on_start,
            SettingControl::UpdateOnStart,
            |p| [p.update_on_start, true],
        ),
    ];
    let list = flags.map(|(label, control, read)| switch(rows, label, control, read).upcast());
    let menu = toggle(
        rows,
        strings.explorer_menu,
        |_| [menu_installed(), true],
        |p| explorer_flip(p, strings.open_in_trame),
    );
    let groups = [group(None, &list), group(None, &[menu.upcast()])];
    page(
        "system",
        (strings.system_section, "computer-symbolic"),
        &groups,
    )
}

pub(super) fn explorer_flip(p: &Preferences, label: &str) -> Preferences {
    let on = !menu_installed();
    if let Err(error) = set_menu(on, label) {
        log_error!("the right-click menu could not change: {error}");
        return p.clone();
    }
    p.with(|next| next.explorer_menu = on)
}

fn read_font(p: &Preferences) -> f64 {
    f64::from(p.font_size)
}

fn write_font(p: &Preferences, value: f64) -> Preferences {
    p.with_font_size(value as f32)
}

pub(super) fn read_interface(p: &Preferences) -> f64 {
    f64::from(p.interface_size)
}

pub(super) fn write_interface(p: &Preferences, value: f64) -> Preferences {
    let steps = (value - f64::from(p.interface_size)) / 10.0;
    p.step_interface_size(steps.round() as i32)
}

pub(super) fn read_language(p: &Preferences) -> u32 {
    position(&LanguageChoice::ALL, &p.language)
}

pub(super) fn write_language(p: &Preferences, index: u32) -> Preferences {
    p.with(|n| n.language = chosen(&LanguageChoice::ALL, index, n.language))
}

pub(super) fn read_side(p: &Preferences) -> u32 {
    position(&PanelSide::ALL, &p.panel_side)
}

pub(super) fn write_side(p: &Preferences, index: u32) -> Preferences {
    p.with(|n| n.panel_side = chosen(&PanelSide::ALL, index, n.panel_side))
}

pub(super) fn read_density(p: &Preferences) -> u32 {
    position(&Density::ALL, &p.density)
}

pub(super) fn write_density(p: &Preferences, index: u32) -> Preferences {
    p.with(|n| n.density = chosen(&Density::ALL, index, n.density))
}

fn chosen<T: Copy>(all: &[T], index: u32, current: T) -> T {
    all.get(index as usize).copied().unwrap_or(current)
}

fn position<T: PartialEq>(all: &[T], current: &T) -> u32 {
    all.iter().position(|c| c == current).unwrap_or_default() as u32
}

pub fn combo(
    rows: &Rc<RowSync>,
    title: &str,
    labels: &[&str],
    (read, write): (Read<u32>, Write<u32>),
) -> adw::ComboRow {
    let row = adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(labels))
        .build();
    let writer = Rc::clone(rows);
    row.connect_selected_notify(move |row| {
        let chosen = row.selected();
        if writer.current().is_some_and(|p| read(&p) != chosen) {
            writer.write(|p| write(p, chosen));
        }
    });
    let shown = row.clone();
    rows.keep(move |p| shown.set_selected(read(p)));
    row
}
