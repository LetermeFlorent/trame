use trame::host::system::{Stat, Strain};

use super::machine::{look, names, texts};
use super::tree::put;
use crate::scratch::Scratch;

fn battery(scratch: &Scratch, name: &str, files: &[(&str, &str)]) {
    for (file, text) in [("type", "Battery\n")].iter().chain(files) {
        let file = format!("sys/class/power_supply/{name}/{file}");
        put(scratch, &file, text.as_bytes());
    }
}

#[test]
fn each_battery_of_the_computer_has_its_own_charge() {
    let scratch = Scratch::new("batteries-two");
    let low = [("capacity", "20\n"), ("status", "Discharging\n")];
    battery(&scratch, "BAT0", &low);
    let mouse = [("capacity", "50\n"), ("scope", "Device\n")];
    battery(&scratch, "hid-mouse", &mouse);
    let alone = look(&scratch, Stat::Battery);
    assert_eq!(texts(&alone), [(0, "20 %")]);
    assert_eq!(alone[0].strain, Strain::High);

    let full = [
        ("capacity", "90\n"),
        ("status", "Charging\n"),
        ("manufacturer", "SANYO\n"),
        ("model_name", "45N1\n"),
    ];
    battery(&scratch, "BAT1", &full);
    let both = look(&scratch, Stat::Battery);
    assert_eq!(texts(&both), [(1, "20 %"), (2, "↑ 90 %")]);
    assert_eq!(names(&both), ["BAT0", "SANYO 45N1"]);
    assert_eq!(
        [both[0].strain, both[1].strain],
        [Strain::High, Strain::Calm]
    );
}
