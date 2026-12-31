use std::sync::{Arc, Mutex};

use super::lock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SessionId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionEvent {
    Output(SessionId),
    Exited(SessionId),
}

pub type Notifier = Arc<dyn Fn(SessionEvent) + Send + Sync>;

pub(super) type Route = Arc<Mutex<(Notifier, SessionId)>>;

impl SessionEvent {
    fn for_session(self, id: SessionId) -> Self {
        match self {
            Self::Output(_) => Self::Output(id),
            Self::Exited(_) => Self::Exited(id),
        }
    }
}

pub(super) fn routed(route: &Route) -> Notifier {
    let route = Arc::clone(route);
    Arc::new(move |event| {
        let (notify, id) = lock(&route).clone();
        notify(event.for_session(id));
    })
}
