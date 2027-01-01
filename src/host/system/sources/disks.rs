use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::mounts::{Mount, mounts};
use super::{disk_space, entries, named, number, real, text};
use crate::host::system::pieces::{Label, Piece, numbered};

const DEEPEST: usize = 8;
const NOT_DISKS: [&str; 2] = ["sr", "fd"];
const BOOT_PART: &str = "boot";

pub struct Disk {
    pub block: String,
    pub piece: Option<Piece>,
    path: PathBuf,
    rank: (bool, bool),
    folders: Vec<PathBuf>,
}

impl Disk {
    pub fn mounted(&self) -> bool {
        !self.folders.is_empty()
    }

    pub fn space(&self) -> Option<[f64; 2]> {
        let spaces = self.folders.iter().filter_map(|folder| disk_space(folder));
        spaces.reduce(|[used, total], more| [used + more[0], total + more[1]])
    }
}

pub fn disks(root: &Path, home: Option<PathBuf>) -> Vec<Disk> {
    let blocks = Blocks::find(root);
    let mut folders = vec![Vec::new(); blocks.disks.len()];
    let first = home.and_then(|home| {
        let first = blocks.holding(&real(home.clone()), DEEPEST)?;
        folders = blocks.folders();
        folders[first] = vec![home];
        Some(first)
    });
    let found = blocks.disks.into_iter().zip(folders).enumerate();
    let disk = |(index, (path, folders)): (usize, (PathBuf, Vec<PathBuf>))| Disk {
        block: named(&path).unwrap_or_default().to_owned(),
        rank: (first != Some(index), folders.is_empty()),
        piece: None,
        path,
        folders,
    };
    let mut disks: Vec<Disk> = found.map(disk).collect();
    disks.sort_by_key(|disk| disk.rank);
    let pieces = numbered(&disks, label);
    for (disk, piece) in disks.iter_mut().zip(pieces) {
        disk.piece = piece;
    }
    disks
}

fn label(disk: &Disk) -> Label {
    let address = disk.block.clone();
    let model = text(&disk.path.join("device/model")).filter(|model| !model.is_empty());
    Label {
        name: model.unwrap_or_else(|| address.clone()),
        address,
    }
}

fn is_disk(disk: &Path) -> bool {
    let name = named(disk).unwrap_or_default();
    let other = NOT_DISKS.iter().any(|kind| name.starts_with(kind)) || name.contains(BOOT_PART);
    !other && disk.join("device").exists() && number(&disk.join("size")) != Some(0.0)
}

struct Blocks<'a> {
    root: &'a Path,
    disks: Vec<PathBuf>,
    mounts: Vec<Mount>,
}

impl<'a> Blocks<'a> {
    fn find(root: &'a Path) -> Self {
        let blocks = entries(&root.join("sys/block")).into_iter();
        let mut disks: Vec<PathBuf> = blocks.filter(|disk| is_disk(disk)).collect();
        disks.sort_by_cached_key(|disk| real(disk.clone()));
        let info = text(&root.join("proc/self/mountinfo")).unwrap_or_default();
        Self {
            root,
            disks,
            mounts: mounts(&info),
        }
    }

    fn folders(&self) -> Vec<Vec<PathBuf>> {
        let mut shortest: BTreeMap<String, &Path> = BTreeMap::new();
        let mut seen: Vec<(&str, &str)> = Vec::new();
        let mut points: Vec<&Mount> = self.mounts.iter().collect();
        points.sort_by_key(|mount| mount.point.as_os_str().len());
        for mount in points {
            let origin = (&*mount.number, &*mount.source);
            if seen.contains(&origin) {
                continue;
            }
            seen.push(origin);
            if let Some(block) = self.block(mount) {
                shortest.entry(block).or_insert(&mount.point);
            }
        }
        let mut folders = vec![Vec::new(); self.disks.len()];
        for (block, point) in shortest {
            if let Some(disk) = self.under(&block, false, DEEPEST) {
                folders[disk].push(self.root.join(point.strip_prefix("/").unwrap_or(point)));
            }
        }
        folders
    }

    fn holding(&self, path: &Path, deep: usize) -> Option<usize> {
        let around = self.mounts.iter().filter(|m| path.starts_with(&m.point));
        let mount = around.max_by_key(|mount| mount.point.components().count())?;
        self.under(&self.block(mount)?, true, deep)
    }

    fn block(&self, mount: &Mount) -> Option<String> {
        let source = mount.source.strip_prefix("/dev/")?;
        let numbered = self.root.join("sys/dev/block").join(&mount.number);
        if numbered.exists() {
            return named(&real(numbered)).map(str::to_owned);
        }
        if let Some(mapped) = source.strip_prefix("mapper/") {
            let blocks = entries(&self.root.join("sys/block")).into_iter();
            let mut same = blocks.filter(|b| text(&b.join("dm/name")).as_deref() == Some(mapped));
            return named(&same.next()?).map(str::to_owned);
        }
        (!source.contains('/')).then(|| source.to_owned())
    }

    fn under(&self, block: &str, loops: bool, deep: usize) -> Option<usize> {
        let deep = deep.checked_sub(1)?;
        let whole = |disk: &PathBuf| named(disk) == Some(block) || disk.join(block).exists();
        if let Some(disk) = self.disks.iter().position(whole) {
            return Some(disk);
        }
        let folder = self.root.join("sys/class/block").join(block);
        let parts = entries(&folder.join("slaves"));
        let mut parts = parts.iter().filter_map(|part| named(part));
        if let Some(disk) = parts.find_map(|part| self.under(part, loops, deep)) {
            return Some(disk);
        }
        let file = text(&folder.join("loop/backing_file")).filter(|_| loops)?;
        self.holding(Path::new(&file), deep)
    }
}
