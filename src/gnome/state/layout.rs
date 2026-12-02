use std::collections::HashSet;
use std::time::Instant;

use trame::desk::{Effect, Effects};
use trame::host::power::Shown;
use trame::preferences::Preferences;
use trame::session::SessionId;
use trame::text::DEFAULT_LINE_HEIGHT;
use trame::theme::{Appearance, Emblem, Theme};
use trame::ui::metrics::UiMetrics;
use trame::ui::{FrameInput, FrameLayout, SidebarMode};
use trame::workspace::Instance;

use super::WindowState;
use super::queries::title_of;
use crate::gnome::view::dressed_colors;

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
            peek: false,
        };
        self.frame = FrameLayout::compute_with(&mut self.text, &input, &mut self.motion);
        self.desk.workspace.sidebar = mode;
        self.motion.finish_layout();
    }

    fn mark_sessions(&mut self) {
        let sessions = &self.desk.sessions;
        self.frame
            .mark_working(&self.desk.workspace, |id| sessions.working(id));
    }

    fn sync_rest(&mut self) {
        let shown: HashSet<SessionId> = self.frame.panes.iter().filter_map(|p| p.active).collect();
        let tabs = self.desk.sessions.map().iter().filter_map(|(&id, s)| {
            Some(Shown {
                id,
                shell: s.shell_id()?,
                shown: shown.contains(&id),
            })
        });
        self.desk.power.set_tabs(tabs);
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
        let preferences = &self.desk.preferences;
        self.metrics = UiMetrics::new(self.window_scale)
            .with_display(preferences.panel_side, preferences.density);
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
                .set_colors(dressed_colors(&self.desk.theme));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::gnome::actions::tests::test_state;

    #[test]
    fn interface_size_is_left_to_the_widget_scale() {
        let mut state = test_state();
        state.window_scale = 2.0;
        state.desk.preferences.interface_size = 150;
        state.apply_scale();
        assert!((state.metrics.scale - 2.0).abs() < f32::EPSILON);
    }
}
