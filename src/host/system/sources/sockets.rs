use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use super::{entries, named, number, text};
use crate::host::system::pieces::{Label, Piece, numbered};

#[derive(Default)]
pub struct Sockets {
    pub pieces: Vec<Option<Piece>>,
    of_core: HashMap<usize, usize>,
}

impl Sockets {
    pub fn several(&self) -> bool {
        self.pieces.len() > 1
    }

    pub fn holding(&self, core: usize) -> Option<usize> {
        self.of_core.get(&core).copied()
    }
}

pub fn sockets(root: &Path) -> Sockets {
    let mut packages: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for folder in entries(&root.join("sys/devices/system/cpu")) {
        let core = named(&folder).and_then(|name| name.strip_prefix("cpu")?.parse().ok());
        let package = number(&folder.join("topology/physical_package_id"));
        if let (Some(core), Some(package)) = (core, package) {
            packages.entry(package as u64).or_default().push(core);
        }
    }
    let made_up = packages.values().all(|cores| cores.len() == 1);
    if packages.len() < 2 || made_up {
        return Sockets::default();
    }
    let models = text(&root.join("proc/cpuinfo")).map(|info| models(&info));
    let models = models.unwrap_or_default();
    let ids: Vec<u64> = packages.keys().copied().collect();
    let pieces = numbered(&ids, |id| {
        let address = format!("#{id}");
        let name = models.get(id).cloned().unwrap_or_else(|| address.clone());
        Label { name, address }
    });
    let cores = packages.into_values().enumerate();
    let of_core = cores.flat_map(|(socket, cores)| cores.into_iter().map(move |c| (c, socket)));
    Sockets {
        pieces,
        of_core: of_core.collect(),
    }
}

fn models(info: &str) -> HashMap<u64, String> {
    let mut models = HashMap::new();
    let mut model = "";
    for line in info.lines() {
        let Some((field, value)) = line.split_once(':') else {
            continue;
        };
        match (field.trim(), value.trim()) {
            ("model name", name) => model = name,
            ("physical id", id) if !model.is_empty() => {
                if let Ok(id) = id.parse() {
                    models.entry(id).or_insert_with(|| model.to_owned());
                }
            }
            _ => {}
        }
    }
    models
}
