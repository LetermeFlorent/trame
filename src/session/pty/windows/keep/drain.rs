use std::fs::File;
use std::io::{self, Read};
use std::os::windows::io::AsRawHandle;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::ERROR_OPERATION_ABORTED;
use windows_sys::Win32::System::IO::CancelSynchronousIo;

use crate::session::journal::Journal;
use crate::session::lock;

const READ_BUFFER: usize = 64 * 1024;
const STACK_SIZE: usize = 256 * 1024;
const CANCEL_STEP: Duration = Duration::from_millis(1);

#[derive(Default)]
struct Stage {
    away: bool,
    reading: bool,
}

#[derive(Default)]
struct Shared {
    stage: Mutex<Stage>,
    changed: Condvar,
}

pub(super) struct Drain {
    shared: Arc<Shared>,
    thread: JoinHandle<()>,
}

impl Drain {
    pub(super) fn new(output: File, journal: Journal) -> io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let own = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("trame-keep-read".into())
            .stack_size(STACK_SIZE)
            .spawn(move || read(&output, &journal, &own))?;
        Ok(Self { shared, thread })
    }

    pub(super) fn start(&self) {
        lock(&self.shared.stage).away = true;
        self.shared.changed.notify_all();
    }

    pub(super) fn stop(&self, limit: Duration) -> bool {
        let deadline = Instant::now() + limit;
        let mut stage = lock(&self.shared.stage);
        stage.away = false;
        while stage.reading {
            if Instant::now() >= deadline {
                return false;
            }
            unsafe { CancelSynchronousIo(self.thread.as_raw_handle()) };
            stage = self
                .shared
                .changed
                .wait_timeout(stage, CANCEL_STEP)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        true
    }
}

fn read(mut output: &File, journal: &Journal, shared: &Shared) {
    let mut buffer = vec![0; READ_BUFFER];
    let mut going = true;
    while going {
        let mut stage = lock(&shared.stage);
        while !stage.away {
            stage = shared
                .changed
                .wait(stage)
                .unwrap_or_else(PoisonError::into_inner);
        }
        stage.reading = true;
        drop(stage);
        going = match output.read(&mut buffer) {
            Ok(count) => {
                journal.record(&buffer[..count]);
                count > 0
            }
            Err(error) => error.raw_os_error() == Some(ERROR_OPERATION_ABORTED.cast_signed()),
        };
        lock(&shared.stage).reading = false;
        shared.changed.notify_all();
    }
}
