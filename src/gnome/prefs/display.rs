mod combo;
mod system;

use std::rc::Rc;

use adw::prelude::*;
use trame::display::{Density, MAX_TERMINAL_FONT_SIZE, MIN_TERMINAL_FONT_SIZE, PanelSide};
use trame::locale::{LanguageChoice, Strings};
use trame::log_error;
use trame::preferences::{MAX_INTERFACE_SIZE, MIN_INTERFACE_SIZE, Preferences};
use trame::ui::frame::SettingControl;

use super::rows::{RowSync, spin, switch};
use super::{group, page};
use crate::app::explorer::{menu_installed, set_menu};
use combo::{chosen, combo, position};

pub(super) use system::system;

const INTERFACE_STEP: f64 = 10.0;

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
        INTERFACE_STEP,
    );
    (sizes, interface)
}

fn sides(strings: &'static Strings) -> [&'static str; 2] {
    PanelSide::ALL.map(|side| match side {
        PanelSide::Left => strings.left,
        PanelSide::Right => strings.right,
    })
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
    let steps = (value - f64::from(p.interface_size)) / INTERFACE_STEP;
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
