use std::collections::HashMap;
use std::sync::Arc;

use swash::shape::ShapeContext;

use super::cells::CellCache;
use super::font::{self, Family, FontId, FontLibrary, MissingFont};
use super::images::ImageCache;
use super::layout::{Shaping, TextLayout, TextStyle};
use super::metrics::CellMetrics;
use super::raster::{GlyphCache, GlyphKey};
use crate::geometry::Point;
use crate::render::{Atlas, Scene};
use crate::theme::Rgba;

type LayoutCache = HashMap<String, Vec<Arc<TextLayout>>>;

pub struct TextSystem {
    pub(super) library: FontLibrary,
    pub(super) terminal: Family,
    interface: Family,
    pub(super) atlas: Atlas,
    pub(super) glyphs: GlyphCache,
    pub(super) cells: CellCache,
    pub(super) images: ImageCache,
    pub(super) shaper: ShapeContext,
    layouts: LayoutCache,
    previous_layouts: LayoutCache,
    advances: HashMap<(char, u32, u16), f32>,
}

impl TextSystem {
    pub fn new(font_size: f32, line_height: f32) -> Result<Self, MissingFont> {
        let system = font::system_fonts();
        let mut library = FontLibrary::new(&system);
        let mut terminal = library.family(&system.terminal);
        if terminal.is_empty() {
            terminal = library.scan_generic(fontdb::Family::Monospace);
        }
        let primary = terminal.primary(&library).ok_or(MissingFont)?;
        let mut interface = library.family(&system.interface);
        if interface.is_empty() {
            interface = library.scan_generic(fontdb::Family::SansSerif);
        }
        if interface.is_empty() {
            interface = terminal.clone();
        }
        let metrics = CellMetrics::measure(library.face(primary), font_size, line_height);
        Ok(Self {
            library,
            terminal,
            interface,
            atlas: Atlas::new(),
            glyphs: GlyphCache::default(),
            cells: CellCache::new(primary, metrics),
            images: ImageCache::default(),
            shaper: ShapeContext::new(),
            layouts: LayoutCache::new(),
            previous_layouts: LayoutCache::new(),
            advances: HashMap::new(),
        })
    }

    pub fn atlas_mut(&mut self) -> &mut Atlas {
        &mut self.atlas
    }

    pub fn cell_metrics(&self) -> CellMetrics {
        self.cells.metrics()
    }

    pub fn set_terminal_font(&mut self, font_size: f32, line_height: f32) {
        let primary: FontId = self.cells.primary();
        let metrics = CellMetrics::measure(self.library.face(primary), font_size, line_height);
        if metrics != self.cells.metrics() {
            self.cells.set_metrics(metrics);
            self.forget_glyphs();
        }
    }

    pub fn layout(&mut self, text: &str, style: TextStyle) -> Arc<TextLayout> {
        if let Some(found) = find_layout(&self.layouts, text, style) {
            return found;
        }
        let layout = find_layout(&self.previous_layouts, text, style).unwrap_or_else(|| {
            let shaping = Shaping {
                context: &mut self.shaper,
                library: &mut self.library,
            };
            Arc::new(shaping.shape(&self.interface, text, style))
        });
        self.layouts
            .entry(text.to_owned())
            .or_default()
            .push(layout.clone());
        layout
    }

    pub fn advance(&mut self, c: char, style: TextStyle) -> f32 {
        let key = (c, style.size.to_bits(), style.weight);
        if let Some(found) = self.advances.get(&key) {
            return *found;
        }
        let width = self.layout(c.encode_utf8(&mut [0; 4]), style).width;
        self.advances.insert(key, width);
        width
    }

    pub fn draw_layout(&mut self, scene: &mut Scene, layout: &TextLayout, pen: Point, color: Rgba) {
        for glyph in &layout.glyphs {
            let position = pen.x + glyph.x;
            let key = GlyphKey::subpixel(glyph.font, glyph.glyph, layout.style.size, position);
            let Some(raster) = self.glyphs.get(&self.library, &mut self.atlas, key) else {
                continue;
            };
            let left = position.floor() + raster.left as f32;
            let top = (pen.y - glyph.y).round() - raster.top as f32;
            scene.glyph(raster.region, left, top, color);
        }
    }

    pub fn set_font_waker(&mut self, wake: impl Fn() + Send + 'static) {
        self.library.set_fallback_waker(Box::new(wake));
    }

    pub fn receive_fonts(&mut self) -> bool {
        let received = self.library.receive_fallbacks();
        if received {
            self.cells.clear();
            self.layouts.clear();
            self.previous_layouts.clear();
            self.advances.clear();
        }
        received
    }

    pub fn end_frame(&mut self) -> bool {
        self.previous_layouts = std::mem::take(&mut self.layouts);
        if !self.atlas.finish_frame() {
            return false;
        }
        self.forget_glyphs();
        true
    }

    pub fn forget_glyphs(&mut self) {
        self.atlas.clear();
        self.glyphs.clear();
        self.cells.clear();
        self.images.clear_regions();
    }
}

fn find_layout(cache: &LayoutCache, text: &str, style: TextStyle) -> Option<Arc<TextLayout>> {
    cache
        .get(text)?
        .iter()
        .find(|layout| layout.style == style)
        .cloned()
}
