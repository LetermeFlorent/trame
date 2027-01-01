mod batteries;
mod cards;
mod disks;
mod mounts;
mod moves;
mod names;
mod sensors;
mod sockets;
mod watched;

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::files::home_dir;

pub use batteries::{Battery, batteries};
pub use cards::{Card, cards};
pub use disks::Disk;
use disks::disks;
use moves::Moves;
pub use sensors::processor_sensors;
pub use sockets::{Sockets, sockets};
pub use watched::Watched;

const SHORT: usize = 64;
const SOON: u64 = 30;
const LATER: u64 = 300;

#[derive(Default)]
pub struct Sources {
    pub cards: Watched<Vec<Card>, SOON>,
    disks: Watched<Vec<Disk>, LATER>,
    pub batteries: Watched<Vec<Battery>, SOON>,
    pub sensors: Watched<Vec<PathBuf>, LATER>,
    moves: Moves,
}

impl Sources {
    pub fn disks(&mut self, root: &Path, now: Instant, blocks: Option<usize>) -> &[Disk] {
        let mounted = self.moves.mounted(root);
        if blocks.is_some_and(|count| self.moves.plugged(count)) || mounted {
            self.disks.forget();
        }
        self.disks.look(now, |_| disks(root, home_dir()))
    }
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    let Ok(found) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = found.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    paths
}

fn named(path: &Path) -> Option<&str> {
    path.file_name()?.to_str()
}

fn real(path: PathBuf) -> PathBuf {
    fs::canonicalize(&path).unwrap_or(path)
}

pub fn text(file: &Path) -> Option<String> {
    let text = fs::read_to_string(file).ok()?;
    Some(text.trim().to_owned())
}

fn short<'a>(file: &Path, bytes: &'a mut [u8; SHORT]) -> Option<&'a str> {
    let count = File::open(file).ok()?.read(bytes).ok()?;
    Some(std::str::from_utf8(&bytes[..count]).ok()?.trim())
}

pub fn number(file: &Path) -> Option<f64> {
    let mut bytes = [0; SHORT];
    let number: f64 = short(file, &mut bytes)?.parse().ok()?;
    (number.is_finite() && number >= 0.0).then_some(number)
}

pub fn frequencies(root: &Path) -> Option<[f64; 2]> {
    let cores = entries(&root.join("sys/devices/system/cpu")).into_iter();
    let cores = cores.map(|core| core.join("cpufreq"));
    let speeds: Vec<f64> = cores
        .filter_map(|core| number(&core.join("scaling_cur_freq")))
        .collect();
    let top = number(&root.join("sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq"))?;
    let fastest = speeds.into_iter().reduce(f64::max)?;
    Some([fastest, top])
}

#[cfg(unix)]
pub fn disk_space(folder: &Path) -> Option<[f64; 2]> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let folder = CString::new(folder.as_os_str().as_bytes()).ok()?;
    let mut found = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe { libc::statvfs(folder.as_ptr(), found.as_mut_ptr()) } != 0 {
        return None;
    }
    let found = unsafe { found.assume_init() };
    let block = found.f_frsize as f64;
    let used = found.f_blocks.saturating_sub(found.f_bfree) as f64 * block;
    let free = found.f_bavail as f64 * block;
    (used + free > 0.0).then_some([used, used + free])
}

#[cfg(not(unix))]
pub fn disk_space(_: &Path) -> Option<[f64; 2]> {
    None
}
