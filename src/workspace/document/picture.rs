use std::io;
use std::path::Path;
use std::sync::Arc;

use resvg::{tiny_skia, usvg};

use crate::files::encode_png;
use crate::files::pictures::{dimensions, image_limits, read_image_bytes};

const PICTURES: [&str; 10] = [
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "tif", "tiff", "svg",
];

const MAX_SVG_SIDE: f32 = 2048.0;

#[derive(Debug)]
pub struct Picture {
    pub bytes: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
}

pub fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| PICTURES.iter().any(|known| ext.eq_ignore_ascii_case(known)))
}

pub(super) fn load(path: &Path) -> io::Result<Picture> {
    let bytes = read_image_bytes(path)?;
    let svg = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
    let bytes = if svg { rasterise(&bytes)? } else { bytes };
    let (width, height) = dimensions(&bytes, image_limits())?;
    Ok(Picture {
        bytes: bytes.into(),
        width,
        height,
    })
}

fn rasterise(svg: &[u8]) -> io::Result<Vec<u8>> {
    let options = usvg::Options::default();
    let tree = usvg::Tree::from_data(svg, &options, &usvg::Resolvers::default())
        .map_err(io::Error::other)?;
    let size = tree.size();
    let scale = (MAX_SVG_SIDE / size.width().max(size.height())).min(1.0);
    let width = (size.width() * scale).ceil() as u32;
    let height = (size.height() * scale).ceil() as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| io::Error::other("the picture is empty"))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let pixels: Vec<u8> = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    encode_png(width as usize, height as usize, &pixels)
}
