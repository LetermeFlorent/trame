use trame::term::CursorShape;
use trame::theme::{Appearance, Rgba, Theme};

use super::palette::{self, Faces};

const SYSTEM_FONT: &str = "Monospace 11";

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub faces: Faces,
    pub font: String,
    pub text_scale: f32,
    pub opacity: f32,
    pub bold_is_bright: bool,
    pub cell_scale: (f32, f32),
    pub cursor: CursorShape,
    pub padded: bool,
    pub style: Option<Appearance>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            faces: palette::gnome(),
            font: SYSTEM_FONT.into(),
            text_scale: 1.0,
            opacity: 1.0,
            bold_is_bright: false,
            cell_scale: (1.0, 1.0),
            cursor: CursorShape::Block,
            padded: true,
            style: None,
        }
    }
}

impl Look {
    pub fn dress(&self, theme: &Theme) -> Theme {
        let appearance = self.style.unwrap_or(theme.appearance);
        let face = match appearance {
            Appearance::Dark => &self.faces.dark,
            Appearance::Light => &self.faces.light,
        };
        let plain = Theme::new(theme.appearance).terminal;
        let (back, tinted) = (face.background, theme.terminal);
        let shift = |own: f32, wanted: f32, base: f32| (own + (wanted - base)).clamp(0.0, 1.0);
        Theme {
            terminal: Rgba::new(
                shift(back.r, tinted.r, plain.r),
                shift(back.g, tinted.g, plain.g),
                shift(back.b, tinted.b, plain.b),
                self.opacity,
            ),
            foreground: face.foreground,
            accent: face.cursor.unwrap_or(face.foreground),
            ansi: face.ansi,
            appearance,
            ..theme.clone()
        }
    }
}
