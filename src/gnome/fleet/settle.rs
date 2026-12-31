use adw::prelude::*;
use trame::host::key::WindowKey;
use trame::host::quit::Quit;
use trame::log_error;

use super::{Fleet, OpenSpec, WindowHandle};

impl Fleet {
    pub fn settle(&mut self, app: &adw::Application, source: Option<WindowKey>) {
        if let Some(key) = source {
            self.share_preferences(key);
        }
        let quits: Vec<(WindowKey, Quit)> = self
            .windows
            .iter()
            .filter_map(|w| w.state.borrow_mut().desk.take_quit().map(|q| (w.key, q)))
            .collect();
        for (key, quit) in quits {
            match quit {
                Quit::Close => self.close_one(app, key),
                Quit::Restart(r) => self.restart_for(app, r),
            }
        }
        let rests = self
            .windows
            .iter()
            .all(|w| w.state.borrow().desk.power.rests());
        let hidden = self
            .windows
            .iter()
            .all(|w| w.state.borrow().desk.power.hidden());
        self.process.follow(rests, hidden);
    }

    fn share_preferences(&mut self, key: WindowKey) {
        let Some(source) = self.windows.iter().find(|w| w.key == key) else {
            return;
        };
        let changed = {
            let known = &source.state.borrow().desk.preferences;
            let same = |w: &WindowHandle| w.state.borrow().desk.preferences == *known;
            let others = self.windows.iter().filter(|w| w.key != key);
            (!others.into_iter().all(same)).then(|| known.clone())
        };
        let Some(prefs) = changed else { return };
        for w in &self.windows {
            let mut s = w.state.borrow_mut();
            let effects = s.desk.follow_preferences(&prefs);
            s.apply(effects);
            drop(s);
            (w.refresh)();
        }
    }

    pub fn open_carried(&mut self, spec: OpenSpec) {
        let slot = self.free_window_slot();
        if let Err(err) = self.spawn_window(slot, spec) {
            log_error!("a carried tab or instance could not open a window: {err}");
        }
    }

    pub fn window(&self, key: WindowKey) -> Option<&WindowHandle> {
        self.windows.iter().find(|w| w.key == key)
    }

    fn close_one(&mut self, app: &adw::Application, key: WindowKey) {
        if self.windows.len() <= 1 {
            return self.close_all(app);
        }
        let Some(idx) = self.windows.iter().position(|w| w.key == key) else {
            return;
        };
        let handle = self.windows.remove(idx);
        handle.state.borrow_mut().desk.transcripts.flush();
        handle.state.borrow_mut().desk.end_sessions();
        handle.state.borrow_mut().desk.saver.stop();
        let slot_idx = handle.state.borrow().desk.saver.slot().index();
        if let Err(err) = self.role.slot(slot_idx).forget() {
            log_error!("a closed window's files could not be removed: {err}");
        }
        handle.window.destroy();
    }

    fn close_all(&mut self, app: &adw::Application) {
        self.exiting = true;
        for w in &self.windows {
            let mut s = w.state.borrow_mut();
            let snap = s.snapshot();
            let effects = s.desk.save_on_exit(snap);
            s.apply(effects);
            s.desk.transcripts.flush();
            s.desk.end_sessions();
        }
        app.quit();
    }
}
