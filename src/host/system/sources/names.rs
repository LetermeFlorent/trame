use std::fs;
use std::path::Path;

use super::{named, text};

const AMD: &str = "1002";
const AMD_NAMES: &str = "usr/share/libdrm/amdgpu.ids";
const ALL_NAMES: [&str; 2] = ["usr/share/hwdata/pci.ids", "usr/share/misc/pci.ids"];

pub fn card_name(root: &Path, device: &Path) -> String {
    let address = named(device).unwrap_or_default();
    known_name(root, device).unwrap_or_else(|| address.to_owned())
}

fn known_name(root: &Path, device: &Path) -> Option<String> {
    let code = |file| {
        let code = text(&device.join(file))?;
        Some(code.trim_start_matches("0x").to_lowercase())
    };
    let (vendor, model) = (code("vendor")?, code("device")?);
    let list = |file| fs::read_to_string(root.join(file)).ok();
    let exact = || {
        let revision = code("revision").filter(|_| vendor == AMD)?;
        amd_name(&list(AMD_NAMES)?, &model, &revision)
    };
    let wide = || {
        let lists = ALL_NAMES.into_iter().filter_map(list);
        lists
            .into_iter()
            .find_map(|list| pci_name(&list, &vendor, &model))
    };
    exact().or_else(wide)
}

fn amd_name(list: &str, model: &str, revision: &str) -> Option<String> {
    list.lines().find_map(|line| {
        let mut fields = line.splitn(3, ',').map(str::trim);
        let same = fields.next()?.eq_ignore_ascii_case(model)
            && fields.next()?.eq_ignore_ascii_case(revision);
        filled(fields.next()?).filter(|_| same)
    })
}

fn pci_name(list: &str, vendor: &str, model: &str) -> Option<String> {
    let of_vendor = |line: &&str| line.strip_prefix(vendor).is_some_and(starts_apart);
    let mut lines = list.lines().skip_while(|line| !of_vendor(line)).skip(1);
    let models = lines
        .by_ref()
        .take_while(|line| line.starts_with(['\t', '#']));
    let name = models
        .filter_map(|line| line.strip_prefix('\t')?.strip_prefix(model))
        .find(|rest| starts_apart(rest))?;
    let sold = name
        .split_once('[')
        .and_then(|(_, rest)| rest.split_once(']'));
    filled(sold.map_or(name, |(sold, _)| sold))
}

fn starts_apart(rest: &str) -> bool {
    rest.starts_with(' ')
}

fn filled(name: &str) -> Option<String> {
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}
