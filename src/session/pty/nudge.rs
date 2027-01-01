use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use super::PtySize;

const DELAY: Duration = Duration::from_millis(300);
const HOLD: Duration = Duration::from_millis(200);

pub(super) fn nudge<T>(
    wanted: Arc<Mutex<PtySize>>,
    resize: impl Fn(PtySize) -> T + Send + 'static,
) {
    let _ = thread::Builder::new()
        .name("trame-nudge".into())
        .spawn(move || {
            thread::sleep(DELAY);
            let size = *wanted.lock().unwrap_or_else(PoisonError::into_inner);
            let off = match size.rows {
                0 | 1 => PtySize::new(1, usize::from(size.cols) + 1),
                rows => PtySize::new(usize::from(rows) - 1, usize::from(size.cols)),
            };
            resize(off);
            thread::sleep(HOLD);
            let size = wanted.lock().unwrap_or_else(PoisonError::into_inner);
            resize(*size);
        });
}
