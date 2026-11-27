use std::time::Instant;

use trame::desk::{Effect, Effects};
use trame::preferences::Preferences;
use trame::session::SessionId;
use trame::text::DEFAULT_LINE_HEIGHT;
use trame::theme::{Appearance, Emblem, Theme};
use trame::ui::{FrameInput, FrameLayout, SidebarMode};
use trame::workspace::Instance;

use super::WindowState;
use super::queries::title_of;

impl WindowState {
    pub fn relayout(&mut self) {
        if self.frame_size.0 < 1.0 || self.frame_size.1 < 1.0 {
            return;
        }
        self.prepare_relayout();
        self.compute_frame();
        self.mark_sessions();
        let grids = self.grids();
        self.desk.resize_shells(&grids);
        self.sync_rest();
    }

    fn prepare_relayout(&mut self) {
        self.text.receive_fonts();
        scale_chrome(self.desk.preferences.interface_size);
        for inst in &self.desk.workspace.instances {
            if let Emblem::Image(id) = inst.emblem {
                self.desk.icons.load(id);
            }
        }
        self.labels = (self.desk.workspace.active_instance())
            .map(Instance::tabs)
            .unwrap_or_default()
            .into_iter()
            .map(|id| (id, self.desk.sessions.label(id)))
            .collect();
        self.motion.tick(Instant::now());
    }

    fn compute_frame(&mut self) {
        let mode = std::mem::replace(&mut self.desk.workspace.sidebar, SidebarMode::Hidden);
        let folder = self.desk.active_folder();
        let update = self
            .desk
            .update
            .offer
            .as_ref()
            .map(|o| o.label(self.desk.strings));
        let (desk, labels) = (&self.desk, &self.labels);
        let title = |id: SessionId| title_of(desk, labels, id);
        let input = FrameInput {
            workspace: &desk.workspace,
            width: self.frame_size.0,
            height: self.frame_size.1,
            metrics: self.metrics,
            maximized: self.maximized,
            fullscreen: self.fullscreen,
            title: &title,
            folder: folder.as_deref(),
            update: update.as_deref(),
            unsaved: !self.desk.saver.keeps_session(),
            update_failed: self.desk.update.failed,
            strings: self.desk.strings,
        };
        self.frame = FrameLayout::compute_with(&mut self.text, &input, &mut self.motion);
        self.desk.workspace.sidebar = mode;
        self.motion.finish_layout();
    }

    pub fn apply(&mut self, effects: Effects) {
        for effect in effects {
            self.apply_one(effect);
        }
    }

    fn apply_one(&mut self, effect: Effect) {
        match effect {
            Effect::Redraw | Effect::HostsChanged => {}
            Effect::Relayout => self.relayout(),
            Effect::Changed => self.relayout(),
            Effect::Rescale => self.apply_scale(),
            Effect::Animate => self.motion.animate_next(),
            Effect::Raise => self.raise = true,
            Effect::StartQueued => {
                let g = self.grids();
                self.desk.start_queued(&g);
            }
            Effect::StartShown => {
                let g = self.grids();
                if self.desk.start_shown(&g) {
                    self.relayout();
                }
            }
            Effect::Typed(id) => self.motion.stop_scroll(id),
        }
    }

    pub fn apply_scale(&mut self) {
        self.metrics = self.desk.preferences.ui_metrics(self.window_scale, 0.0);
        let font = self.desk.preferences.font_pixels(self.window_scale);
        self.text.set_terminal_font(font, DEFAULT_LINE_HEIGHT);
        self.relayout();
    }

    pub fn set_preferences(&mut self, preferences: Preferences) {
        let effects = self.desk.store_preferences(preferences);
        self.apply(effects);
    }

    pub fn set_appearance(&mut self, appearance: Appearance) {
        if appearance != self.desk.theme.appearance {
            self.desk.theme = Theme::new(appearance);
            self.desk
                .sessions
                .set_colors(self.desk.theme.reported_colors());
        }
    }
}

const BASE_DPI: i32 = 96 * 1024;
const PERCENT: i32 = 100;

fn chrome_dpi(size: u16) -> i32 {
    BASE_DPI * i32::from(size) / PERCENT
}

fn scale_chrome(size: u16) {
    if !gtk::is_initialized_main_thread() {
        return;
    }
    if let Some(settings) = gtk::Settings::default() {
        let dpi = chrome_dpi(size);
        if settings.gtk_xft_dpi() != dpi {
            settings.set_gtk_xft_dpi(dpi);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_dpi_follows_interface_size() {
        assert_eq!(chrome_dpi(100), BASE_DPI);
        assert_eq!(chrome_dpi(150), BASE_DPI * 3 / 2);
        assert_eq!(chrome_dpi(80), BASE_DPI * 4 / 5);
    }
}
