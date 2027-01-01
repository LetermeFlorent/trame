use std::path::{Path, PathBuf};

use super::{entries, named, text};
use crate::host::system::pieces::{Label, Piece, numbered};

pub struct Battery {
    pub folder: PathBuf,
    pub piece: Option<Piece>,
}

pub fn batteries(root: &Path) -> Vec<Battery> {
    let supplies = entries(&root.join("sys/class/power_supply")).into_iter();
    let folders: Vec<PathBuf> = supplies.filter(|supply| is_battery(supply)).collect();
    let pieces = numbered(&folders, |folder| {
        let address = named(folder).unwrap_or_default().to_owned();
        let parts = ["manufacturer", "model_name"].map(|file| text(&folder.join(file)));
        let name = parts.into_iter().flatten().collect::<Vec<_>>().join(" ");
        let name = Some(name.trim().to_owned()).filter(|name| !name.is_empty());
        Label {
            name: name.unwrap_or_else(|| address.clone()),
            address,
        }
    });
    let batteries = folders.into_iter().zip(pieces);
    batteries
        .map(|(folder, piece)| Battery { folder, piece })
        .collect()
}

fn is_battery(supply: &Path) -> bool {
    text(&supply.join("type")).as_deref() == Some("Battery")
        && text(&supply.join("scope")).as_deref() != Some("Device")
}
