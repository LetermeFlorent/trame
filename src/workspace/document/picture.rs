use std::io;
use std::path::Path;
use std::sync::Arc;

use crate::files::pictures::{dimensions, image_limits, read_image_bytes};

const PICTURES: [&str; 9] = [
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "tif", "tiff",
];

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
    let (width, height) = dimensions(&bytes, image_limits())?;
    Ok(Picture {
        bytes: bytes.into(),
        width,
        height,
    })
}
