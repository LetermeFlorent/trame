use trame::preferences::{Preferences, Recall};
use trame::ui::frame::{SettingControl, ToggleRow};
use trame::ui::{FrameLayout, Hit};

use crate::sidebar::settings::{english, page};

fn recalls(layout: &FrameLayout) -> [&ToggleRow; 3] {
    std::array::from_fn(|index| &page(layout).toggles[index])
}

#[test]
fn the_three_switches_follow_the_preferences_in_order() {
    let layout = english(&Preferences::default());
    let toggles = &page(&layout).toggles;
    let controls: Vec<_> = toggles.iter().map(|toggle| toggle.control).collect();
    assert_eq!(controls, Recall::ALL.map(SettingControl::Recall));
    for toggle in toggles {
        assert!(toggle.on && toggle.enabled);
        assert!(toggle.line.rect.contains(toggle.switch.center()));
    }
    for pair in toggles.windows(2) {
        assert!(pair[0].line.rect.bottom() <= pair[1].line.rect.y);
    }
}

#[test]
fn a_switch_that_depends_on_one_turned_off_shows_off_and_still_takes_clicks() {
    for (off, shown) in [
        (Recall::Instances, [false, false, false]),
        (Recall::Tabs, [true, false, false]),
        (Recall::Text, [true, true, false]),
    ] {
        let layout = english(&Preferences::default().toggle(off));
        for (toggle, on) in recalls(&layout).into_iter().zip(shown) {
            assert_eq!(toggle.on, on, "{off:?}");
            assert!(toggle.enabled, "{off:?}");
            let hit = layout.hit(toggle.line.rect.center(), false);
            assert_eq!(hit, Some(Hit::Setting(toggle.control)), "{off:?}");
        }
    }
}
