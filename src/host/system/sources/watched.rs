use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Watched<T, const SECONDS: u64> {
    found: T,
    seen: Option<Instant>,
}

impl<T: Default, const SECONDS: u64> Watched<T, SECONDS> {
    const EVERY: Duration = Duration::from_secs(SECONDS);

    pub fn look(&mut self, now: Instant, find: impl FnOnce(T) -> T) -> &T {
        let fresh = |seen| now.saturating_duration_since(seen) < Self::EVERY;
        if !self.seen.is_some_and(fresh) {
            self.seen = Some(now);
            self.found = find(std::mem::take(&mut self.found));
        }
        &self.found
    }

    pub fn forget(&mut self) {
        self.seen = None;
    }
}
