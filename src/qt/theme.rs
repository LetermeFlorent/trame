use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub type Rgb = (u8, u8, u8);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KdeColors {
    pub scheme: String,
    pub background: Rgb,
    pub text: Rgb,
    pub accent: Rgb,
}

impl Default for KdeColors {
    fn default() -> Self {
        Self {
            scheme: String::from("BreezeDark"),
            background: (35, 38, 41),
            text: (252, 252, 252),
            accent: (61, 174, 233),
        }
    }
}

pub fn parse(text: &str) -> KdeColors {
    let mut colors = KdeColors::default();
    let mut section = "";
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            section = name;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        match (section, key) {
            ("General", "ColorScheme") if !value.is_empty() => colors.scheme = value.to_string(),
            ("Colors:Window", "BackgroundNormal") => set(&mut colors.background, value),
            ("Colors:Window", "ForegroundNormal") => set(&mut colors.text, value),
            ("Colors:Selection", "BackgroundNormal") => set(&mut colors.accent, value),
            _ => {}
        }
    }
    colors
}

fn set(target: &mut Rgb, value: &str) {
    if let Some(rgb) = triplet(value) {
        *target = rgb;
    }
}

fn triplet(value: &str) -> Option<Rgb> {
    let mut parts = value.split(',').map(|part| part.trim().parse::<u8>());
    let rgb = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
    parts.next().is_none().then_some(rgb)
}

fn config_path() -> Option<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("kdeglobals"))
}

pub fn load() -> KdeColors {
    config_path().map(|path| load_from(&path)).unwrap_or_default()
}

fn load_from(path: &Path) -> KdeColors {
    fs::read_to_string(path).map(|text| parse(&text)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_colors_and_scheme() {
        let text = "[General]\nColorScheme=BreezeLight\n\n[Colors:Window]\nBackgroundNormal=239,240,241\nForegroundNormal=35,38,39\n\n[Colors:Selection]\nBackgroundNormal=61, 174, 233\n";
        let colors = parse(text);
        assert_eq!(colors.scheme, "BreezeLight");
        assert_eq!(colors.background, (239, 240, 241));
        assert_eq!(colors.text, (35, 38, 39));
        assert_eq!(colors.accent, (61, 174, 233));
    }

    #[test]
    fn missing_file_gives_defaults() {
        let path = env::temp_dir().join("trame-no-such-kdeglobals");
        assert_eq!(load_from(&path), KdeColors::default());
    }

    #[test]
    fn bad_value_keeps_default() {
        let text = "[Colors:Window]\nBackgroundNormal=300,1,2\nForegroundNormal=1,2\n[Colors:Selection]\nBackgroundNormal=a,b,c\n";
        assert_eq!(parse(text), KdeColors::default());
    }
}
