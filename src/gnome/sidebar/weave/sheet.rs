use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use gtk::gdk;

use super::texture;

pub const STEP: Duration = Duration::from_millis(66);
const STEPS: u32 = 36;
const KEPT: usize = 1024;

type Key = (i32, [u8; 4], u32);

thread_local! {
    static SHEET: RefCell<HashMap<Key, gdk::MemoryTexture>> = RefCell::default();
}

pub fn step_at(elapsed: Duration) -> u32 {
    (elapsed.as_millis() / STEP.as_millis() % u128::from(STEPS)) as u32
}

pub fn woven(side: i32, color: &gdk::RGBA, step: u32) -> Option<gdk::MemoryTexture> {
    let key = (side, bytes(color), step % STEPS);
    SHEET.with_borrow_mut(|sheet| {
        if let Some(known) = sheet.get(&key) {
            return Some(known.clone());
        }
        if sheet.len() >= KEPT {
            sheet.clear();
        }
        let fresh = texture(side, color, key.2 as f32 / STEPS as f32)?;
        sheet.insert(key, fresh.clone());
        Some(fresh)
    })
}

fn bytes(color: &gdk::RGBA) -> [u8; 4] {
    let byte = |value: f32| (value * 255.0).round() as u8;
    [
        byte(color.red()),
        byte(color.green()),
        byte(color.blue()),
        byte(color.alpha()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_follow_the_clock_and_come_round() {
        assert_eq!(step_at(Duration::ZERO), 0);
        assert_eq!(step_at(STEP - Duration::from_millis(1)), 0);
        assert_eq!(step_at(STEP), 1);
        assert_eq!(step_at(STEP * STEPS), 0);
        assert!(step_at(Duration::MAX) < STEPS);
    }

    #[test]
    fn one_picture_serves_every_tab_and_colors_stay_apart() {
        let (red, blue) = (gdk::RGBA::RED, gdk::RGBA::BLUE);
        let first = woven(16, &red, 3).unwrap();
        assert_eq!(woven(16, &red, 3), Some(first.clone()));
        assert_eq!(woven(16, &red, 3 + STEPS), Some(first.clone()));
        for other in [woven(16, &blue, 3), woven(16, &red, 4), woven(18, &red, 3)] {
            assert_ne!(other, Some(first.clone()));
        }
    }

    #[test]
    fn the_sheet_never_grows_without_end() {
        for side in 1..=(KEPT as i32 / STEPS as i32 + 2) {
            for step in 0..STEPS {
                assert!(woven(side, &gdk::RGBA::GREEN, step).is_some());
            }
        }
        assert!(SHEET.with_borrow(HashMap::len) <= KEPT);
    }
}
