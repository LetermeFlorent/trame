use std::cell::OnceCell;
use std::io::Read;
use std::path::PathBuf;

use gtk::{gdk, gio, glib};
use trame::theme::Rgba;

use super::elf::elf_section;

const GNOME: &str = include_str!("gnome.palette");
const DEFAULT_ID: &str = "gnome";
const SUFFIX: &str = ".palette";
const APP_ID: &str = "org.gnome.Ptyxis";
const USER_DIR: &str = "palettes";
const RESOURCE_DIR: &str = "/org/gnome/Ptyxis/palettes/";
const PROGRAM: &str = "ptyxis";
const SECTION: &[u8] = b".gresource";
const MAX_USER_BYTES: u64 = 64 * 1024;
const SINGLE: &str = "Palette";
const LIGHT: &str = "Light";
const DARK: &str = "Dark";
const COLORS: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub foreground: Rgba,
    pub background: Rgba,
    pub cursor: Option<Rgba>,
    pub ansi: [Rgba; COLORS],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Faces {
    pub light: Face,
    pub dark: Face,
}

pub fn gnome() -> Faces {
    parse(GNOME).expect("the bundled GNOME palette is valid")
}

pub fn lookup(id: &str) -> Faces {
    if id == DEFAULT_ID || id.is_empty() || id.contains(['/', '\\', '\0']) {
        return gnome();
    }
    let file = format!("{id}{SUFFIX}");
    user_palette(&file)
        .or_else(|| bundled_palette(&file))
        .as_deref()
        .and_then(parse)
        .unwrap_or_else(gnome)
}

fn user_palette(file: &str) -> Option<String> {
    let path: PathBuf = [glib::user_data_dir(), APP_ID.into(), USER_DIR.into()]
        .iter()
        .collect();
    read_capped(&path.join(file))
}

pub fn read_capped(path: &std::path::Path) -> Option<String> {
    let mut text = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_USER_BYTES + 1)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() as u64 <= MAX_USER_BYTES).then_some(text)
}

fn bundled_palette(file: &str) -> Option<String> {
    thread_local! {
        static RESOURCE: OnceCell<Option<gio::Resource>> = const { OnceCell::new() };
    }
    let path = format!("{RESOURCE_DIR}{file}");
    RESOURCE.with(|cell| {
        let resource = cell.get_or_init(program_resource).as_ref()?;
        let data = resource
            .lookup_data(&path, gio::ResourceLookupFlags::NONE)
            .ok()?;
        String::from_utf8(data.to_vec()).ok()
    })
}

fn program_resource() -> Option<gio::Resource> {
    let binary = std::fs::read(glib::find_program_in_path(PROGRAM)?).ok()?;
    let range = elf_section(&binary, SECTION)?;
    gio::Resource::from_data(&glib::Bytes::from(&binary[range])).ok()
}

pub fn parse(text: &str) -> Option<Faces> {
    let file = glib::KeyFile::new();
    file.load_from_data(text, glib::KeyFileFlags::NONE).ok()?;
    if !file.has_group(LIGHT) && !file.has_group(DARK) {
        let only = face(&file, SINGLE)?;
        return Some(Faces {
            light: only.clone(),
            dark: only,
        });
    }
    Some(Faces {
        light: face(&file, LIGHT)?,
        dark: face(&file, DARK)?,
    })
}

fn face(file: &glib::KeyFile, group: &str) -> Option<Face> {
    let color = |key: &str| {
        let text = file.string(group, key).ok()?;
        let parsed = gdk::RGBA::parse(text.as_str()).ok()?;
        let channel = |value: f32| (value * f32::from(u8::MAX)).round() as u8;
        Some(Rgba::rgb8(
            channel(parsed.red()),
            channel(parsed.green()),
            channel(parsed.blue()),
        ))
    };
    let mut ansi = [Rgba::BLACK; COLORS];
    for (index, slot) in ansi.iter_mut().enumerate() {
        *slot = color(&format!("Color{index}"))?;
    }
    Some(Face {
        foreground: color("Foreground")?,
        background: color("Background")?,
        cursor: color("CursorBackground").or_else(|| color("Cursor")),
        ansi,
    })
}
