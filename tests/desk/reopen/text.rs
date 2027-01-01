use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use trame::desk::{Desk, Grids, Placement};
use trame::host::persist::{Role, load_from};
use trame::preferences::{Preferences, SshHost};
use trame::session::{SessionId, TRANSCRIPT_SAVE_INTERVAL};

use super::{add, reopen};
use crate::sandbox::Sandbox;
use crate::saved::desk_in;
use crate::tabs::opened;

const WORDS: &str = "words-to-keep";
const TIMEOUT: Duration = Duration::from_secs(40);

fn print(desk: &Desk, id: SessionId) {
    let session = desk.sessions.get(id).expect("the shell");
    let line = format!("\r\n{WORDS}\r\n");
    session.terminal().feed(line.as_bytes());
}

fn shows(desk: &Desk, id: SessionId, words: &str) -> bool {
    let terminal = desk.sessions.get(id).expect("the shell").terminal();
    let grid = terminal.screen().grid();
    (grid.first_line()..grid.end_line())
        .filter_map(|line| grid.line(line))
        .any(|row| row.text().contains(words))
}

fn set_text_recall(desk: &mut Desk, restore_text: bool) {
    let next = Preferences {
        restore_text,
        ..desk.preferences.clone()
    };
    let _ = desk.store_preferences(next);
}

fn closed_with_words(desk: &mut Desk) {
    let id = add(desk, Placement::Tab, "closed");
    desk.start_queued(&Grids::default());
    print(desk, id);
    let _ = desk.close_tab(false, id);
}

fn save_texts(desk: &mut Desk) {
    let _ = desk.transcript_deadline(Instant::now() + TRANSCRIPT_SAVE_INTERVAL);
    desk.transcripts.flush();
}

fn files_with_words(folder: &Path) -> usize {
    let entries = fs::read_dir(folder).expect("the text folder");
    entries
        .filter_map(|entry| fs::read_to_string(entry.ok()?.path()).ok())
        .filter(|text| text.contains(WORDS))
        .count()
}

#[test]
fn the_text_comes_back_only_while_the_setting_is_on() {
    let (mut desk, _) = opened();
    closed_with_words(&mut desk);
    let id = reopen(&mut desk);
    assert!(shows(&desk, id, WORDS));
    closed_with_words(&mut desk);
    set_text_recall(&mut desk, false);
    set_text_recall(&mut desk, true);
    let id = reopen(&mut desk);
    assert!(!shows(&desk, id, WORDS));
    set_text_recall(&mut desk, false);
    closed_with_words(&mut desk);
    set_text_recall(&mut desk, true);
    let id = reopen(&mut desk);
    assert!(!shows(&desk, id, WORDS));
}

#[test]
fn the_text_of_a_closed_tab_leaves_the_disk_and_still_comes_back() {
    let sandbox = Sandbox::new("desk-reopen-disk");
    let mut desk = desk_in(&sandbox);
    add(&mut desk, Placement::Tab, "stays");
    let id = add(&mut desk, Placement::Tab, "closed");
    desk.start_queued(&Grids::default());
    print(&desk, id);
    save_texts(&mut desk);
    let folder = desk.saver.transcript_dir().expect("a text folder");
    assert_eq!(files_with_words(&folder), 1);
    let _ = desk.close_tab(false, id);
    save_texts(&mut desk);
    assert_eq!(files_with_words(&folder), 0);
    let id = reopen(&mut desk);
    assert!(shows(&desk, id, WORDS));
}

#[test]
fn a_restored_tab_closed_before_it_was_shown_keeps_its_text() {
    let sandbox = Sandbox::new("desk-reopen-waiting");
    let mut first = desk_in(&sandbox);
    add(&mut first, Placement::Tab, "stays");
    let id = add(&mut first, Placement::Tab, "closed");
    first.start_queued(&Grids::default());
    print(&first, id);
    let _ = first.save_on_exit(None);
    let path = first.saver.slot().session_path().expect("a session file");
    let snapshot = load_from(&path, &mut Role::Guest).expect("a saved session");
    drop(first);
    let mut second = desk_in(&sandbox);
    assert!(second.restore(Some(&snapshot)));
    let waiting = second.workspace.tabs()[1];
    let _ = second.close_tab(false, waiting);
    save_texts(&mut second);
    let id = reopen(&mut second);
    assert!(shows(&second, id, WORDS));
}

fn wait_for(desk: &Desk, id: SessionId, words: &str) {
    let give_up = Instant::now() + TIMEOUT;
    while !shows(desk, id, words) {
        assert!(Instant::now() < give_up, "{words} never came");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn an_ssh_tab_connects_again_to_the_same_remote_session() {
    let (mut desk, _) = opened();
    let host = SshHost::parse("me@trame.invalid").expect("valid host");
    let id = add(&mut desk, Placement::Tab, "remote");
    desk.workspace.set_tab_host(id, Some(host.clone()));
    desk.transcripts.adopt(id, Some("kept-key"));
    desk.start_queued(&Grids::default());
    wait_for(&desk, id, "trame.invalid");
    assert!(!shows(&desk, id, "trame-kept-key"));
    desk.preferences.keep_remote_tasks = true;
    let _ = desk.close_tab(false, id);
    let new = reopen(&mut desk);
    assert_eq!(desk.workspace.tab_host(new), Some(&host));
    assert_eq!(desk.transcripts.key(new), Some("kept-key"));
    wait_for(&desk, new, "trame-kept-key");
}
