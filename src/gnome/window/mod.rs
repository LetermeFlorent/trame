mod actions;
pub mod input;
mod layers;
mod pointer;
mod setup;
pub(super) mod timer;

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Instant;

use adw::prelude::*;
use trame::desk::DeskSetup;
use trame::host::key::WindowKey;
use trame::host::persist::{self, Slot};
use trame::host::update::UpdateStatus;
use trame::preferences::Preferences;
use trame::session::SessionId;
use trame::workspace::WindowSnapshot;

use super::fleet::{Fleet, OpenSpec, WindowHandle};
use super::notify::GnomeNotices;
use super::panes::PaneViews;
use super::picture::PictureOverlay;
use super::pixels;
use super::shell::Shell;
use super::state::WindowState;

pub struct WindowCtx {
    pub key: WindowKey,
    pub app: adw::Application,
    pub fleet: Weak<RefCell<Fleet>>,
    pub window: adw::ApplicationWindow,
    pub state: Rc<RefCell<WindowState>>,
    pub panes: RefCell<PaneViews>,
    pub picture: PictureOverlay,
    pub shell: Shell,
    pub notices: RefCell<GnomeNotices>,
    pub stack: gtk::Overlay,
    pub wake: RefCell<Option<timer::Wake>>,
    pub updated: Cell<Instant>,
    pub weaving: RefCell<Option<gtk::glib::SourceId>>,
    pub menu_tab: Cell<Option<SessionId>>,
}

impl WindowCtx {
    pub fn exiting(&self) -> bool {
        self.fleet.upgrade().is_some_and(|f| f.borrow().exiting)
    }
}

pub struct BuildRequest<'a> {
    pub app: &'a adw::Application,
    pub fleet: &'a Weak<RefCell<Fleet>>,
    pub key: WindowKey,
    pub slot: Slot,
    pub shared: Option<Preferences>,
    pub spec: OpenSpec,
    pub update: &'a UpdateStatus,
}

pub fn build_handle(req: BuildRequest<'_>) -> Result<WindowHandle, String> {
    let (prefs, snap) = initial_prefs(&req.spec, req.shared, &req.slot);
    let (window, w, h) = setup::build_gtk_window(req.app, snap);
    let session_slot: Rc<RefCell<Weak<WindowCtx>>> = Rc::new(RefCell::new(Weak::new()));
    let state = Rc::new(RefCell::new(WindowState::new(
        DeskSetup {
            preferences: prefs,
            slot: req.slot,
            notifier: setup::session_notifier(&session_slot),
            appearance: setup::current_appearance(),
            icon_dir: persist::icon_dir(),
        },
        (w as f32, h as f32),
        pixels::device_scale(&window),
    )?));
    setup::init_desk(&state, req.spec, req.update, snap)?;
    let ctx = setup::assemble_ctx(setup::CtxParts {
        app: req.app,
        fleet: req.fleet,
        key: req.key,
        window,
        state: Rc::clone(&state),
        session_slot,
    });
    let c = Rc::clone(&ctx);
    let refresh: Box<dyn Fn()> = Box::new(move || timer::refresh(&c));
    layers::window_signals(&ctx);
    input::attach(&ctx);
    ctx.window.present();
    timer::refresh(&ctx);
    Ok(WindowHandle {
        key: req.key,
        window: ctx.window.clone(),
        state,
        refresh,
    })
}

fn initial_prefs(
    spec: &OpenSpec,
    shared: Option<Preferences>,
    slot: &Slot,
) -> (Preferences, Option<WindowSnapshot>) {
    let saved = match spec {
        OpenSpec::Normal(snap, _) => snap.as_ref(),
        _ => None,
    };
    let prefs = shared
        .or_else(|| saved.map(|s| s.preferences.clone()))
        .unwrap_or_default()
        .sanitized();
    let snap = saved.and_then(|s| s.window).filter(|_| slot.owns());
    (prefs, snap)
}
