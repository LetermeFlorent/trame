use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::names::card_name;
use super::{SHORT, entries, named, number, real, short};
use crate::host::system::pieces::{Label, Piece, numbered};

const BUSY: &str = "gpu_busy_percent";
const HEAT: &str = "temp1_input";
const ASLEEP: [&str; 2] = ["suspended", "suspending"];

pub struct Card {
    link: PathBuf,
    device: PathBuf,
    pub sensor: Option<PathBuf>,
    pub piece: Option<Piece>,
}

impl Card {
    pub fn asleep(&self) -> bool {
        let mut bytes = [0; SHORT];
        let status = short(&self.device.join("power/runtime_status"), &mut bytes);
        status.is_some_and(|status| ASLEEP.contains(&status))
    }

    fn there(&self) -> bool {
        self.device.join(BUSY).exists() && self.sensor.as_ref().is_none_or(|heat| heat.exists())
    }

    pub fn busy(&self) -> Option<f64> {
        number(&self.device.join(BUSY))
    }

    pub fn memory(&self) -> Option<[f64; 2]> {
        let used = number(&self.device.join("mem_info_vram_used"))?;
        Some([used, memory(&self.device)?])
    }
}

pub fn cards(root: &Path, before: Vec<Card>) -> Vec<Card> {
    let mut links = entries(&root.join("sys/class/drm"));
    links.retain(|link| is_card(link) && link.join("device").join(BUSY).exists());
    let known = |link: &PathBuf| before.iter().any(|card| card.link == *link);
    if links.len() == before.len() && links.iter().all(known) && before.iter().all(Card::there) {
        return before;
    }
    let links = links.into_iter();
    let found: BTreeMap<PathBuf, PathBuf> = links
        .map(|link| (real(link.join("device")), link))
        .collect();
    let card = |(device, link): (PathBuf, PathBuf)| Card {
        sensor: sensor(&device),
        link,
        device,
        piece: None,
    };
    let mut cards: Vec<Card> = found.into_iter().map(card).collect();
    cards.sort_by_cached_key(|card| Reverse(memory(&card.device).unwrap_or_default() as u64));
    let pieces = numbered(&cards, |card| Label {
        name: card_name(root, &card.device),
        address: named(&card.device).unwrap_or_default().to_owned(),
    });
    for (card, piece) in cards.iter_mut().zip(pieces) {
        card.piece = piece;
    }
    cards
}

fn is_card(link: &Path) -> bool {
    let number = named(link).and_then(|name| name.strip_prefix("card"));
    number.is_some_and(|number| number.parse::<u32>().is_ok())
}

fn memory(device: &Path) -> Option<f64> {
    number(&device.join("mem_info_vram_total"))
}

fn sensor(device: &Path) -> Option<PathBuf> {
    let sensors = entries(&device.join("hwmon")).into_iter();
    sensors
        .map(|sensor| sensor.join(HEAT))
        .find(|heat| heat.exists())
}
