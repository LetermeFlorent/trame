use std::time::{Duration, Instant};

use trame::session::SessionId;

use super::{Draw, HIDDEN_FRAME, STEP, WATCHED_FRAME, frame_of, next_draw, whole_ms};
use crate::gnome::actions::tests::test_state;
use crate::random::Random;

const MOST_MS: usize = 400;

#[test]
fn an_output_is_drawn_within_its_frame_and_never_delays_an_earlier_wake() {
    let mut random = Random::from_clock();
    let seed = random.seed;
    let start = Instant::now();
    let mut later = |from: Instant| from + Duration::from_millis(random.below(MOST_MS) as u64);
    for _ in 0..2000 {
        let updated = start;
        let now = later(updated);
        let planned = later(updated);
        let planned = (planned != updated).then_some(planned);
        for frame in [WATCHED_FRAME, STEP, HIDDEN_FRAME] {
            let drawn = match next_draw(updated, now, frame, planned) {
                Draw::Now => {
                    assert!(now >= updated + frame, "seed {seed}: too early");
                    now
                }
                Draw::Planned => planned.expect("a planned wake"),
                Draw::At(at) => {
                    assert_eq!(at, updated + frame, "seed {seed}");
                    assert!(planned.is_none_or(|p| p > at), "seed {seed}: wake lost");
                    at
                }
            };
            assert!(drawn <= now.max(updated + frame), "seed {seed}: too late");
        }
    }
}

#[test]
fn a_wake_never_comes_before_its_time() {
    let mut random = Random::from_clock();
    let seed = random.seed;
    assert_eq!(whole_ms(Duration::ZERO), Duration::ZERO);
    for _ in 0..500 {
        let wait = Duration::from_nanos(random.below(40_000_000) as u64);
        let waited = whole_ms(wait);
        assert!(waited >= wait, "seed {seed}: {wait:?} cut to {waited:?}");
        assert!(waited - wait < Duration::from_millis(1), "seed {seed}");
        assert_eq!(waited.subsec_nanos() % 1_000_000, 0, "seed {seed}");
    }
}

#[test]
fn the_tab_in_use_is_drawn_first_and_a_hidden_window_last() {
    let mut state = test_state();
    let ws = &mut state.desk.workspace;
    ws.add_instance(None, SessionId(1));
    ws.add_tab(SessionId(2));
    let watched = ws.active_tab().expect("a tab in use");
    let other = SessionId(3 - watched.0);
    assert_eq!(frame_of(&state, watched), WATCHED_FRAME);
    assert_eq!(frame_of(&state, other), STEP);
    assert_eq!(frame_of(&state, SessionId(99)), STEP);
    state.hidden = true;
    assert_eq!(frame_of(&state, watched), HIDDEN_FRAME);
}
