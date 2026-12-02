use trame::theme::{Appearance, Rgba, Swatch, Theme};

use super::elf::elf_section;
use super::palette::{gnome, lookup, parse, read_capped};
use super::settings::style;
use super::{Look, profile_path};

#[test]
fn gnome_palette_matches_ptyxis_defaults() {
    let faces = gnome();
    assert_eq!(faces.dark.background, Rgba::hex(0x1c1c1f));
    assert_eq!(faces.dark.foreground, Rgba::hex(0xffffff));
    assert_eq!(faces.dark.cursor, Some(Rgba::hex(0xffffff)));
    assert_eq!(faces.dark.ansi[1], Rgba::hex(0xc01c28));
    assert_eq!(faces.light.background, Rgba::hex(0xffffff));
    assert_eq!(faces.light.ansi[15], Rgba::hex(0xffffff));
}

#[test]
fn palette_without_light_and_dark_serves_both() {
    let colors: String = (0..16)
        .map(|i| format!("Color{i}=#0000{i:02x}\n"))
        .collect();
    let text = format!("[Palette]\nName=One\nForeground=#eeeeee\nBackground=#101010\n{colors}");
    let faces = parse(&text).expect("single face palette parses");
    assert_eq!(faces.light, faces.dark);
    assert_eq!(faces.dark.cursor, None);
    assert_eq!(faces.dark.ansi[15], Rgba::hex(0x00000f));
}

#[test]
fn broken_or_unknown_palette_falls_back_to_gnome() {
    assert!(parse("[Light]\nForeground=#fff\n").is_none());
    assert_eq!(lookup("../not-a-palette"), gnome());
}

#[test]
fn dressed_theme_takes_ptyxis_colors_and_keeps_the_tint() {
    let look = Look::default();
    let plain = Theme::new(Appearance::Dark);
    let dressed = look.dress(&plain);
    assert_eq!(dressed.terminal, Rgba::hex(0x1c1c1f));
    assert_eq!(dressed.accent, Rgba::hex(0xffffff));
    assert_eq!(dressed.ansi, gnome().dark.ansi);
    assert_eq!(dressed.chrome, plain.chrome);
    let tinted = look.dress(&plain.tinted(Some(Swatch::Blue)));
    assert_ne!(tinted.terminal, dressed.terminal);
}

#[test]
fn profile_path_rejects_unsafe_uuids() {
    assert_eq!(
        profile_path("22ad91c02385626555ab91c86b0ae5ec").as_deref(),
        Some("/org/gnome/Ptyxis/Profiles/22ad91c02385626555ab91c86b0ae5ec/")
    );
    assert_eq!(profile_path(""), None);
    assert_eq!(profile_path("../x"), None);
}

#[test]
fn ptyxis_interface_style_overrides_the_appearance() {
    assert_eq!(style("dark"), Some(Appearance::Dark));
    assert_eq!(style("light"), Some(Appearance::Light));
    assert_eq!(style("system"), None);
    let look = Look {
        style: Some(Appearance::Light),
        ..Look::default()
    };
    let dressed = look.dress(&Theme::new(Appearance::Dark));
    assert_eq!(dressed.appearance, Appearance::Light);
    assert_eq!(dressed.terminal, gnome().light.background);
}

#[test]
fn elf_sections_are_found_by_name_and_garbage_is_refused() {
    let own = std::fs::read("/proc/self/exe").expect("test binary");
    let text = elf_section(&own, b".text").expect("own .text section");
    assert!(!text.is_empty() && text.end <= own.len());
    assert_eq!(elf_section(&own, b".no-such-section"), None);
    assert_eq!(elf_section(b"\x7fELF\x02\x01 short", b".text"), None);
    assert_eq!(elf_section(b"not an elf at all", b".text"), None);
}

#[test]
fn user_palettes_over_64_kib_are_refused() {
    let dir = std::env::temp_dir().join(format!("trame-palette-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let (small, big) = (dir.join("small.palette"), dir.join("big.palette"));
    std::fs::write(&small, "x".repeat(64 * 1024)).expect("small file");
    std::fs::write(&big, "x".repeat(64 * 1024 + 1)).expect("big file");
    let (small, big) = (read_capped(&small), read_capped(&big));
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert_eq!(small.map(|t| t.len()), Some(64 * 1024));
    assert_eq!(big, None);
}

#[test]
fn built_in_palettes_come_from_the_installed_ptyxis() {
    if gtk::glib::find_program_in_path("ptyxis").is_none() {
        return;
    }
    assert_ne!(lookup("Aci"), gnome());
}
