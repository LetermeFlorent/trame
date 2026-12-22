mod first_frame;
mod opened;
mod peers;
mod quit;
mod saved;
mod surface;
mod update;

use std::cell::RefCell;
use std::collections::HashMap;
use std::error::Error;
use std::time::Instant;

use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;

use trame::desk::{Desk, DeskSetup};
use trame::host::persist::{self, Slot};
use trame::preferences::Preferences;
use trame::render::Scene;
use trame::ui::FrameView;
use trame::workspace::Snapshot;

use super::{Copied, Memo, Pointer, Running, Selecting};
use crate::app::notice::Notifier;
use crate::app::visibility::Visibility;
use crate::app::{AppEvent, explorer, relay, window};

use first_frame::first_frame;
pub use opened::Opened;
use surface::Surface;

pub struct WindowSetup {
    pub proxy: EventLoopProxy<AppEvent>,
    pub saved: Option<Snapshot>,
    pub slot: Slot,
    pub shared: Option<Preferences>,
}

impl Running {
    pub fn open_window(
        event_loop: &ActiveEventLoop,
        setup: WindowSetup,
    ) -> Result<Opened, Box<dyn Error>> {
        let WindowSetup {
            proxy,
            saved,
            slot,
            shared,
        } = setup;
        let window = saved
            .as_ref()
            .and_then(|snapshot| snapshot.window)
            .filter(|_| slot.owns());
        let mut preferences = shared
            .or_else(|| saved.as_ref().map(|snapshot| snapshot.preferences.clone()))
            .unwrap_or_default()
            .sanitized();
        preferences.explorer_menu = explorer::menu_installed();
        let surface = Surface::open(event_loop, window, &preferences)?;
        let desk = Desk::new(DeskSetup {
            preferences,
            slot,
            notifier: relay::session_notifier(proxy.clone(), surface.window.id()),
            appearance: window::appearance(&surface.window),
            icon_dir: persist::icon_dir(),
        });
        let mut running = Self::with_surface(surface, proxy.clone(), desk);
        let waker = relay::picture_waker(proxy, running.window.id());
        running.text.set_image_waker(waker);
        running.desk.saver.remember_window(window);
        Ok(Opened { running, saved })
    }

    pub fn about_to_wait(&mut self) -> Option<Instant> {
        self.sync_graphics();
        let retry = self.visibility.retry(&self.window);
        self.desk
            .power
            .set_background(self.visibility.seen_hidden());
        let save = self.save_deadline();
        let now = Instant::now();
        let text = self.desk.transcript_deadline(now);
        let loader = self.loader_wake(now);
        let work = self.work_wake(now);
        let files = self.files_wake(now);
        let secret = self.desk.sessions.secret_deadline(now);
        let documents = self.save_documents(now);
        let followed = self.follow_documents(now);
        let remote = self.desk.redial(now);
        self.apply(remote.effects);
        save.into_iter()
            .chain(text)
            .chain(retry)
            .chain(loader)
            .chain(work)
            .chain(files)
            .chain(secret)
            .chain(documents)
            .chain(followed)
            .chain(remote.value)
            .chain(self.desk.power.deadline())
            .min()
    }

    fn with_surface(mut surface: Surface, proxy: EventLoopProxy<AppEvent>, desk: Desk) -> Self {
        let first = first_frame(&mut surface, &desk);
        Self {
            desk,
            notifier: Notifier::default(),
            window: surface.window,
            graphics: surface.graphics,
            text: surface.text,
            scene: Scene::new(0.0, 0.0),
            metrics: first.metrics,
            window_scale: surface.window_scale,
            keymap: Memo::default(),
            links: RefCell::default(),
            proxy,
            labels: HashMap::new(),
            frame: first.frame,
            motion: first.motion,
            view: FrameView::focused(),
            pointer: Pointer::default(),
            drag: None,
            editing: None,
            setting_field: None,
            menu: None,
            peek: false,
            settings: None,
            picture: None,
            selecting: Selecting::default(),
            copied: Copied::default(),
            modifiers: ModifiersState::empty(),
            visibility: Visibility::default(),
            loader: None,
            ime: None,
            documents: HashMap::new(),
            look_at: None,
            tree: Default::default(),
        }
    }
}
