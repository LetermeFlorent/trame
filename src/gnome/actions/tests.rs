use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use trame::desk::DeskSetup;
use trame::display::Platform;
use trame::host::persist::Slot;
use trame::input::{ACTIONS, Combo, Command, Keymap, Overrides};
use trame::locale::Language;
use trame::preferences::Preferences;
use trame::session::SessionId;
use trame::theme::Appearance;
use trame::ui::frame::{EditTarget, MenuEntry};
use trame::workspace::Edge;

use super::commands::{NAMES, accel_table};
use super::menus::label;
use super::targets::{Act, INSTANCE_ACTS, PANE_ACTS, TAB_ACTS, run_on};
use crate::gnome::state::WindowState;

type GtkJob = Box<dyn FnOnce() + Send>;
type GtkDone = Sender<thread::Result<()>>;

pub(crate) fn with_gtk(job: impl FnOnce() + Send + 'static) {
    static QUEUE: OnceLock<Mutex<Sender<(GtkJob, GtkDone)>>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (queue, jobs) = channel::<(GtkJob, GtkDone)>();
        thread::spawn(move || {
            let ready = adw::init().is_ok();
            for (job, done) in jobs {
                let result = match ready {
                    true => catch_unwind(AssertUnwindSafe(job)),
                    false => Ok(()),
                };
                let _ = done.send(result);
            }
        });
        Mutex::new(queue)
    });
    let (done, wait) = channel();
    let sent = queue.lock().map(|q| q.send((Box::new(job), done)));
    assert!(matches!(sent, Ok(Ok(()))));
    if let Ok(Err(panic)) = wait.recv() {
        resume_unwind(panic);
    }
}

pub(crate) fn test_state() -> WindowState {
    test_state_with(Preferences::default(), 1.0)
}

pub(crate) fn test_state_with(preferences: Preferences, scale: f32) -> WindowState {
    let setup = DeskSetup {
        preferences,
        slot: Slot::new(None, 0),
        notifier: Arc::new(|_| {}),
        appearance: Appearance::Dark,
        icon_dir: None,
    };
    WindowState::new(setup, (1180.0, 740.0), scale).unwrap()
}

#[test]
fn tab_action_focuses_its_pane_before_editing() {
    let mut state = test_state();
    let ws = &mut state.desk.workspace;
    ws.add_instance(None, SessionId(1));
    ws.split_active(SessionId(2), Edge::Right);
    let other = ws.add_instance(None, SessionId(3));
    assert_eq!(ws.active_tab(), Some(SessionId(3)));
    let rename = Act::Edit(MenuEntry::Rename);
    let shown = run_on(&mut state, false, EditTarget::Tab(SessionId(1)), rename);
    assert_eq!(shown, Some(MenuEntry::Rename));
    assert_eq!(state.desk.workspace.active_tab(), Some(SessionId(1)));
    let ssh = Act::Edit(MenuEntry::Ssh);
    let shown = run_on(&mut state, false, EditTarget::Instance(other), ssh);
    assert_eq!(shown, Some(MenuEntry::Ssh));
    assert_eq!(state.desk.workspace.active_tab(), Some(SessionId(3)));
    run_on(&mut state, false, EditTarget::Tab(SessionId(2)), Act::Close);
    assert!(state.desk.workspace.locate(SessionId(2)).is_none());
}

#[test]
fn action_names_are_unique_and_scoped() {
    let mut names: Vec<&str> = INSTANCE_ACTS.iter().map(|(n, _)| *n).collect();
    assert!(names.iter().all(|n| n.starts_with("instance-")));
    assert!(TAB_ACTS.iter().all(|(n, _)| n.starts_with("tab-")));
    assert!(PANE_ACTS.iter().all(|(n, _)| n.starts_with("pane-")));
    names.extend(TAB_ACTS.iter().map(|(n, _)| *n));
    names.extend(PANE_ACTS.iter().map(|(n, _)| *n));
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count);
}

#[test]
fn every_key_binds_one_action_and_ctrl_c_stays_with_the_shell() {
    let copy = ACTIONS.iter().position(|c| *c == Command::Copy).unwrap();
    let combo = |text| Combo::parse(text).unwrap();
    let copy_keys = vec![combo("Ctrl+Shift+C"), combo("Ctrl+C")];
    let overrides = Overrides::default()
        .with_keys(copy, copy_keys, Platform::Linux)
        .with_keys(0, vec![combo("Ctrl+Shift+Y")], Platform::Linux);
    let table = accel_table(&Keymap::new(Platform::Linux, &overrides));
    let all: Vec<Combo> = table.iter().flat_map(|(_, c)| c.clone()).collect();
    assert!(
        all.iter()
            .all(|c| all.iter().filter(|o| *o == c).count() == 1)
    );
    assert_eq!(table[0], ("new-tab", vec![combo("Ctrl+Shift+Y")]));
    assert_eq!(table[copy], ("copy", vec![combo("Ctrl+Shift+C")]));
    assert!(
        NAMES
            .iter()
            .all(|n| NAMES.iter().filter(|o| *o == n).count() == 1)
    );
}

#[test]
fn every_menu_action_has_a_label_in_every_language() {
    let acts = INSTANCE_ACTS.iter().chain(&TAB_ACTS).chain(&PANE_ACTS);
    for language in [Language::English, Language::French] {
        for (name, act) in acts.clone() {
            assert!(!label(language.strings(), *act).is_empty(), "{name}");
        }
    }
}
