use std::io;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, mpsc};

use super::event::{Notifier, Route, SessionId, routed};
use super::pty::{self, Attached, PtyOptions, PtySize, ShellCommand};
use super::{Session, replay, threads, title};
use crate::host::power;
use crate::term::ReportedColors;

pub struct SessionOptions<'a> {
    pub shell: &'a ShellCommand,
    pub cwd: Option<&'a Path>,
    pub rows: usize,
    pub cols: usize,
    pub history: usize,
    pub colors: ReportedColors,
    pub transcript: &'a [u8],
}

impl Session {
    pub fn spawn(id: SessionId, options: &SessionOptions, notify: Notifier) -> io::Result<Self> {
        let rows = options.rows.max(1);
        let cols = options.cols.max(1);
        let spawned = pty::spawn(&PtyOptions {
            shell: options.shell,
            cwd: options.cwd,
            size: PtySize::new(rows, cols),
        })?;
        let started = Attached {
            spawned,
            backlog: Vec::new(),
            size: PtySize::new(rows, cols),
        };
        Self::start(id, options, started, notify)
    }

    pub fn attach(
        id: SessionId,
        name: &str,
        options: &SessionOptions,
        notify: Notifier,
    ) -> io::Result<Self> {
        let session = Self::start(id, options, pty::attach(name)?, notify)?;
        if let Some(pty) = &session.pty {
            power::wake(pty.process_id());
            pty.nudge(Arc::clone(&session.wanted));
        }
        Ok(session)
    }

    fn start(
        id: SessionId,
        options: &SessionOptions,
        started: Attached,
        notify: Notifier,
    ) -> io::Result<Self> {
        let Attached {
            spawned,
            backlog,
            size,
        } = started;
        let (rows, cols) = (usize::from(size.rows), usize::from(size.cols));
        let terminal = replay::restored(options, &backlog, (rows, cols));
        let terminal = Arc::new(Mutex::new(terminal));
        let journal = spawned.journal.map(Arc::new);
        let (input, queue) = mpsc::channel();
        let pending = Arc::new(AtomicBool::new(false));
        let route: Route = Arc::new(Mutex::new((notify, id)));
        let notify = routed(&route);
        threads::spawn_writer(spawned.writer, queue)?;
        threads::spawn_reader(threads::Reader {
            id,
            source: spawned.reader,
            shell: spawned.pty.process_id(),
            terminal: terminal.clone(),
            journal: journal.clone(),
            input: input.clone(),
            pending: pending.clone(),
            notify: notify.clone(),
        })?;
        threads::spawn_waiter(id, spawned.child, notify)?;
        Ok(Self {
            id,
            terminal,
            input,
            pending,
            route,
            journal,
            pty: Some(spawned.pty),
            tab: spawned.tab,
            size: (rows, cols),
            wanted: Arc::new(Mutex::new(PtySize::new(rows, cols))),
            shell: title::shell_name(&options.shell.program),
        })
    }
}
