use std::io;
use std::path::PathBuf;

use trame::host::program::{Place, place};

#[test]
fn a_program_replaced_while_it_runs_keeps_its_first_place() {
    let kept = Place::new();
    let start = PathBuf::from("/home/me/bin/trame");
    let first = kept.first(|| Ok(start.clone())).expect("a place");
    assert_eq!(first, start);
    for later in [
        "/home/me/bin/trame (deleted)",
        "/home/me/bin/trame.prev",
        "",
    ] {
        let place = kept.first(|| Ok(later.into())).expect("a place");
        assert_eq!(place, start);
    }
    let place = kept.first(|| Err(io::Error::other("gone")));
    assert_eq!(place.expect("a place"), start);
}

#[test]
fn a_place_that_could_not_be_read_is_asked_again() {
    let kept = Place::new();
    assert!(kept.first(|| Err(io::Error::other("not yet"))).is_err());
    let place = kept.first(|| Ok("/bin/trame".into())).expect("a place");
    assert_eq!(place, PathBuf::from("/bin/trame"));
}

#[test]
fn the_running_program_is_found() {
    assert_eq!(
        place().expect("a place"),
        std::env::current_exe().expect("a place")
    );
}
