use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use trame::desk::{Desk, DeskSetup};
use trame::host::persist::Slot;
use trame::preferences::Preferences;
use trame::session::SessionId;
use trame::theme::Appearance;

const TIMEOUT: Duration = Duration::from_secs(40);

pub fn desk() -> Desk {
    Desk::new(DeskSetup {
        preferences: Preferences::default(),
        slot: Slot::new(None, 0),
        notifier: Arc::new(|_| {}),
        appearance: Appearance::Dark,
        icon_dir: None,
    })
}

pub fn screen(desk: &Desk, id: SessionId) -> String {
    let terminal = desk.sessions.get(id).expect("the shell").terminal();
    let grid = terminal.screen().grid();
    (grid.first_line()..grid.end_line())
        .filter_map(|line| grid.line(line))
        .map(|row| row.text())
        .collect()
}

pub fn wait_for(desk: &Desk, id: SessionId, word: &str) {
    let limit = Instant::now() + TIMEOUT;
    while !screen(desk, id).contains(word) {
        let shown = screen(desk, id);
        assert!(Instant::now() < limit, "{word} never came: {shown:?}");
        thread::sleep(Duration::from_millis(20));
    }
}
