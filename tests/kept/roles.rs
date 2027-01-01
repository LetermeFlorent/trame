use std::fs;
use std::path::PathBuf;
use std::process;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use trame::files::start_log;
use trame::session::pty::{keep_sessions, kept_names};
use trame::session::{Session, SessionId, SessionOptions};
use trame::term::ReportedColors;

use super::process::eventually;
use super::update::update_twice;
use super::window::{
    LONG_JOB, PROGRAM, SIZE, Window, folder, keep, later, role, shell, sum, tell, told_path,
};

pub const KILLED: &str = "killed";
#[cfg(windows)]
pub const JOB: &str = "job";
#[cfg(windows)]
pub const LOCKED: &str = "locked";
pub const MUTE: &str = "mute";
pub const BROKEN: &str = "broken";
pub const DEEP: &str = "deep";
pub const UPDATED: &str = "updated";
pub const SEEN: (u32, u32) = (23, 1009);
pub const LATE: (u32, u32) = (1234, 4321);

const STAY: Duration = Duration::from_secs(60);

#[test]
fn a_window_of_its_own() {
    match role().as_deref() {
        Some(KILLED) => wait_for_the_kill(),
        #[cfg(windows)]
        Some(role @ (JOB | LOCKED)) => {
            enter_a_job(role == JOB);
            wait_for_the_kill();
        }
        Some(MUTE) => without_a_keeper(quiet_program(), folder()),
        Some(BROKEN) => {
            let program = told_path().with_extension("program");
            fs::write(&program, "no program").expect("a file");
            without_a_keeper(program.clone(), folder());
            let _ = fs::remove_file(program);
        }
        Some(DEEP) => without_a_keeper(PathBuf::from(PROGRAM), folder().join("d".repeat(120))),
        Some(UPDATED) => update_twice(),
        _ => {}
    }
}

fn wait_for_the_kill() {
    keep();
    let shell = shell();
    let options = SessionOptions {
        shell: &shell,
        cwd: None,
        rows: usize::from(SIZE.rows),
        cols: usize::from(SIZE.cols),
        history: 1000,
        colors: ReportedColors::default(),
        transcript: b"",
    };
    let session = Session::spawn(SessionId(1), &options, Arc::new(|_| {})).expect("a session");
    let (command, told) = sum(SEEN.0, SEEN.1);
    session.write(format!("{command}\r"));
    let shown = || screen_shows(&session, &told).then_some(());
    eventually(shown).expect("the shell answers");
    session.write(format!("{}\r", later(&sum(LATE.0, LATE.1).0)));
    let typed = format!("{}*{}", LATE.0, LATE.1);
    let shown = || screen_shows(&session, &typed).then_some(());
    eventually(shown).expect("the late line is typed");
    let tab = session.live().expect("a kept shell");
    let shell = session.shell_id().expect("a shell");
    tell(&format!("{tab} {shell}"));
    thread::sleep(STAY);
    process::exit(1);
}

fn screen_shows(session: &Session, text: &str) -> bool {
    let terminal = session.terminal();
    let screen = terminal.screen();
    (0..screen.rows()).any(|row| screen.grid().row(row).text().contains(text))
}

fn without_a_keeper(program: PathBuf, folder: PathBuf) {
    let log = told_path().with_extension("log");
    start_log(log.clone());
    keep_sessions(program, folder);
    let mut window = Window::open();
    assert_eq!(window.spawned.pty.live(), None);
    assert!(kept_names().is_empty() || role().as_deref() != Some(DEEP));
    window.compute(1234, 4321);
    let told = fs::read_to_string(&log).expect("a log");
    let _ = fs::remove_file(&log);
    assert!(told.contains("the session keeper"), "{told}");
    window.enter(LONG_JOB);
    drop(window.spawned.pty);
}

#[cfg(unix)]
fn quiet_program() -> PathBuf {
    ["/bin/true", "/usr/bin/true"]
        .into_iter()
        .map(PathBuf::from)
        .find(|path| path.is_file())
        .expect("a program that says nothing")
}

#[cfg(windows)]
fn quiet_program() -> PathBuf {
    let root = std::env::var_os("SystemRoot").expect("a Windows folder");
    PathBuf::from(root).join(r"System32\hostname.exe")
}

#[cfg(windows)]
fn enter_a_job(with_a_way_out: bool) {
    use std::ptr::null;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_BREAKAWAY_OK,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    if with_a_way_out {
        limits.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_BREAKAWAY_OK;
    }
    unsafe {
        let job = CreateJobObjectW(null(), null());
        let set = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        );
        assert_ne!(set, 0, "the job has its limits");
        let joined = AssignProcessToJobObject(job, GetCurrentProcess());
        assert_ne!(joined, 0, "the window is in the job");
    }
}
