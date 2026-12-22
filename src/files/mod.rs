mod capture;
mod icons;
mod log;
mod modes;
mod open;
mod picker;
pub mod pictures;
mod places;
mod quoting;
mod text;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use modes::keep_mode;

pub(crate) use modes::{append_file, create_file, create_folder};

pub use capture::{
    CAPTURE_MAX_AGE, capture_name, captures_folder, encode_png, remove_old_captures, save_capture,
};
pub use icons::{ICON_SIZE, IconStore, fingerprint, fit, import_icon, load_icon};
pub use log::{LogFile, record_error, start_log};
pub use modes::private_folder;
pub use open::{is_web, open_link};
#[cfg(all(unix, not(target_os = "macos")))]
pub use picker::path_from_uri;
pub use picker::{PickRequest, pick_folder, pick_image};
pub use places::{home_dir, short_path};
pub use quoting::{join_paths, quote_path};
pub use text::{Loaded, MAX_TEXT, TextFile};

const TEMPORARY_SUFFIX: &str = ".tmp";

pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    if let Some(folder) = path.parent() {
        create_folder(folder)?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(TEMPORARY_SUFFIX);
    let temporary = PathBuf::from(temporary);
    fill(&temporary, &path, bytes)
        .and_then(|()| fs::rename(&temporary, &path))
        .inspect_err(|_| {
            let _ = fs::remove_file(&temporary);
        })
}

fn fill(temporary: &Path, path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = create_file(temporary)?;
    keep_mode(path, &file)?;
    file.write_all(bytes)?;
    file.sync_all()
}
