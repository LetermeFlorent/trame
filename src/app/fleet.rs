use std::error::Error;
use std::mem;
use std::path::PathBuf;

use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

use trame::host::persist::{free_slot, live_marks};
use trame::host::{door::TabChange, quit::Quit};
use trame::log_error;
use trame::workspace::Snapshot;

use super::App;
use super::running::{Running, WindowSetup};

impl App {
    pub(super) fn open_saved(&mut self, event_loop: &ActiveEventLoop) {
        let mut failure = None;
        let marks = live_marks(&self.saved);
        for saved in mem::take(&mut self.saved) {
            let folder = self.opened.take();
            if let Err(error) = self.launch(event_loop, saved.slot, saved.snapshot, folder) {
                log_error!("a saved window could not open: {error}");
                failure = Some(error);
            }
        }
        if self.role.owns()
            && let Some(running) = self.windows.first_mut()
        {
            running.adopt_live(marks);
        }
        if self.windows.is_empty() {
            self.failure = failure;
            event_loop.exit();
        }
    }

    pub(super) fn open_another(&mut self, event_loop: &ActiveEventLoop, folder: Option<PathBuf>) {
        if self.windows.is_empty() {
            return;
        }
        let slot = free_slot(self.windows.iter().map(Running::slot));
        match self.launch(event_loop, slot, None, folder) {
            Ok(()) => self
                .windows
                .iter()
                .last()
                .map_or((), Running::bring_forward),
            Err(error) => log_error!("a new window could not open: {error}"),
        }
    }

    pub(super) fn change_tab(&mut self, change: &TabChange) {
        self.windows
            .iter_mut()
            .any(|running| running.change_tab(change));
    }

    pub(super) fn show_tab(&mut self, tab: &str) {
        self.windows
            .iter_mut()
            .any(|running| running.bring_tab(tab));
    }

    pub(super) fn on(
        &mut self,
        event_loop: &ActiveEventLoop,
        id: WindowId,
        act: impl FnOnce(&mut Running),
    ) {
        if let Some(running) = self.windows.iter_mut().find(|running| running.id() == id) {
            act(running);
        }
        self.share_preferences(id);
        self.settle(event_loop);
    }

    pub(super) fn settle(&mut self, event_loop: &ActiveEventLoop) {
        let out = self.windows.iter_mut().find_map(|running| {
            let id = running.id();
            running.take_out().map(|(lifted, at)| (id, lifted, at))
        });
        if let Some((id, lifted, at)) = out {
            self.drop_out(event_loop, id, lifted, at);
        }
        let quits: Vec<(WindowId, Quit)> = self
            .windows
            .iter_mut()
            .filter_map(|running| running.take_quit().map(|quit| (running.id(), quit)))
            .collect();
        for (id, quit) in quits {
            match quit {
                Quit::Close => self.close_window(event_loop, id),
                Quit::Restart(restart) => self.restart_for(event_loop, restart),
            }
        }
        self.process.follow(
            self.windows.iter().all(Running::rests),
            self.windows.iter().all(Running::hidden),
        );
    }

    fn launch(
        &mut self,
        event_loop: &ActiveEventLoop,
        slot: usize,
        saved: Option<Snapshot>,
        folder: Option<PathBuf>,
    ) -> Result<(), Box<dyn Error>> {
        let shared = self
            .windows
            .first()
            .map(|running| running.preferences().clone());
        let slot = self.role.slot(slot);
        let setup = WindowSetup {
            proxy: self.proxy.clone(),
            saved,
            slot,
            shared,
        };
        let opened = Running::open_window(event_loop, setup)?;
        let mut running = opened.show(&self.update, folder)?;
        self.offer.opened(&mut running);
        self.windows.push(running);
        Ok(())
    }

    fn close_window(&mut self, event_loop: &ActiveEventLoop, id: WindowId) {
        if self.windows.len() <= 1 {
            return event_loop.exit();
        }
        let Some(index) = self.windows.iter().position(|running| running.id() == id) else {
            return;
        };
        let mut running = self.windows.remove(index);
        running.retire();
        if let Err(error) = self.role.slot(running.slot()).forget() {
            log_error!("a closed window's files could not be removed: {error}");
        }
    }

    fn share_preferences(&mut self, id: WindowId) {
        let Some(source) = self.windows.iter().find(|running| running.id() == id) else {
            return;
        };
        let preferences = source.preferences();
        if self
            .windows
            .iter()
            .all(|running| running.preferences() == preferences)
        {
            return;
        }
        let preferences = preferences.clone();
        for running in &mut self.windows {
            running.follow_preferences(&preferences);
        }
    }
}
