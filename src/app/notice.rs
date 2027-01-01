#[cfg(windows)]
mod tray;

use trame::desk::Alert;
use winit::event_loop::EventLoopProxy;
use winit::window::Window;

use super::AppEvent;
use tray::Tray;

pub struct Notifier {
    proxy: EventLoopProxy<AppEvent>,
    tray: Option<Tray>,
}

impl Notifier {
    pub fn new(proxy: EventLoopProxy<AppEvent>) -> Self {
        Self { proxy, tray: None }
    }

    pub fn show(&mut self, window: &Window, alert: Alert) {
        if self.tray.is_none() {
            self.tray = Tray::open(&self.proxy, window);
        }
        if let Some(tray) = &self.tray {
            tray.show(alert);
        }
    }

    pub fn clear(&mut self) {
        self.tray = None;
    }
}

#[cfg(not(windows))]
mod tray {
    use super::{Alert, AppEvent, EventLoopProxy, Window};

    pub enum Tray {}

    impl Tray {
        pub fn open(_proxy: &EventLoopProxy<AppEvent>, _window: &Window) -> Option<Self> {
            None
        }

        pub fn show(&self, _alert: Alert) {
            match *self {}
        }
    }
}
