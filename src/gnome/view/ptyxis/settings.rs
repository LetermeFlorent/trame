use gtk::gio;
use gtk::prelude::*;
use trame::term::CursorShape;
use trame::theme::Appearance;

use super::{Look, palette, profile_path};

const INTERFACE_SCHEMA: &str = "org.gnome.desktop.interface";
const MONOSPACE_KEY: &str = "monospace-font-name";
const TEXT_SCALE_KEY: &str = "text-scaling-factor";
const APP_SCHEMA: &str = "org.gnome.Ptyxis";
const DEFAULT_PROFILE_KEY: &str = "default-profile-uuid";
const USE_SYSTEM_FONT_KEY: &str = "use-system-font";
const FONT_KEY: &str = "font-name";
const CURSOR_KEY: &str = "cursor-shape";
const NO_PADDING_KEY: &str = "disable-padding";
const STYLE_KEY: &str = "interface-style";
const LIGHT: &str = "light";
const DARK: &str = "dark";
const PROFILE_SCHEMA: &str = "org.gnome.Ptyxis.Profile";
const PALETTE_KEY: &str = "palette";
const OPACITY_KEY: &str = "opacity";
const BOLD_BRIGHT_KEY: &str = "bold-is-bright";
const CELL_WIDTH_KEY: &str = "cell-width-scale";
const CELL_HEIGHT_KEY: &str = "cell-height-scale";
const IBEAM: &str = "ibeam";
const UNDERLINE: &str = "underline";

pub type Watch = dyn Fn(&gio::Settings, &str);

const INTERFACE_KEYS: [&str; 2] = [MONOSPACE_KEY, TEXT_SCALE_KEY];
const APP_KEYS: [&str; 6] = [
    DEFAULT_PROFILE_KEY,
    STYLE_KEY,
    USE_SYSTEM_FONT_KEY,
    FONT_KEY,
    CURSOR_KEY,
    NO_PADDING_KEY,
];
const PROFILE_KEYS: [&str; 5] = [
    PALETTE_KEY,
    OPACITY_KEY,
    BOLD_BRIGHT_KEY,
    CELL_WIDTH_KEY,
    CELL_HEIGHT_KEY,
];

pub fn load(watch: &Watch) -> (Look, Vec<gio::Settings>) {
    let mut look = Look::default();
    let mut kept = Vec::new();
    if let Some(interface) = open(INTERFACE_SCHEMA, None, watch, &INTERFACE_KEYS) {
        look.font = text(&interface, MONOSPACE_KEY).unwrap_or(look.font);
        look.text_scale = number(&interface, TEXT_SCALE_KEY).unwrap_or(look.text_scale);
        kept.push(interface);
    }
    let Some(app) = open(APP_SCHEMA, None, watch, &APP_KEYS) else {
        return (look, kept);
    };
    let path = read_app(&app, &mut look);
    kept.push(app);
    if let Some(profile) = path.and_then(|p| open(PROFILE_SCHEMA, Some(&p), watch, &PROFILE_KEYS)) {
        read_profile(&profile, &mut look);
        kept.push(profile);
    }
    (look, kept)
}

fn read_app(app: &gio::Settings, look: &mut Look) -> Option<String> {
    if flag(app, USE_SYSTEM_FONT_KEY) == Some(false)
        && let Some(font) = text(app, FONT_KEY)
    {
        look.font = font;
    }
    look.cursor = text(app, CURSOR_KEY).map_or(look.cursor, |name| cursor_shape(&name));
    look.padded = flag(app, NO_PADDING_KEY) != Some(true);
    look.style = text(app, STYLE_KEY).and_then(|name| style(&name));
    text(app, DEFAULT_PROFILE_KEY).and_then(|uuid| profile_path(&uuid))
}

fn read_profile(profile: &gio::Settings, look: &mut Look) {
    if let Some(id) = text(profile, PALETTE_KEY) {
        look.faces = palette::lookup(&id);
    }
    look.opacity = number(profile, OPACITY_KEY).map_or(look.opacity, |o| o.clamp(0.0, 1.0));
    look.bold_is_bright = flag(profile, BOLD_BRIGHT_KEY).unwrap_or(look.bold_is_bright);
    look.cell_scale = (
        number(profile, CELL_WIDTH_KEY).map_or(look.cell_scale.0, |s| s.max(1.0)),
        number(profile, CELL_HEIGHT_KEY).map_or(look.cell_scale.1, |s| s.max(1.0)),
    );
}

fn open(schema: &str, path: Option<&str>, watch: &Watch, keys: &[&str]) -> Option<gio::Settings> {
    gio::SettingsSchemaSource::default()?.lookup(schema, true)?;
    let settings = match path {
        Some(path) => gio::Settings::with_path(schema, path),
        None => gio::Settings::new(schema),
    };
    for key in keys.iter().filter(|key| has(&settings, key)) {
        watch(&settings, key);
    }
    Some(settings)
}

fn has(settings: &gio::Settings, key: &str) -> bool {
    settings
        .settings_schema()
        .is_some_and(|schema| schema.has_key(key))
}

fn text(settings: &gio::Settings, key: &str) -> Option<String> {
    let value = has(settings, key).then(|| settings.string(key))?;
    (!value.is_empty()).then(|| value.into())
}

fn number(settings: &gio::Settings, key: &str) -> Option<f32> {
    has(settings, key).then(|| settings.double(key) as f32)
}

fn flag(settings: &gio::Settings, key: &str) -> Option<bool> {
    has(settings, key).then(|| settings.boolean(key))
}

pub fn style(name: &str) -> Option<Appearance> {
    match name {
        LIGHT => Some(Appearance::Light),
        DARK => Some(Appearance::Dark),
        _ => None,
    }
}

fn cursor_shape(name: &str) -> CursorShape {
    match name {
        IBEAM => CursorShape::Bar,
        UNDERLINE => CursorShape::Underline,
        _ => CursorShape::Block,
    }
}
