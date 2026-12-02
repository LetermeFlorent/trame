use trame::desk::{Closing, HostForm, written_by_hand};
use trame::preferences::{Preferences, SshHost};
use trame::theme::{Appearance, Theme};
use trame::ui::frame::SettingControl;

use crate::gnome::state::WindowState;
use crate::gnome::view::dressed_colors;

impl WindowState {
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

    pub fn store_host(&mut self, entry: &mut HostForm) -> Option<SshHost> {
        let out = self.desk.store_host(entry);
        self.apply(out.effects);
        out.value
    }

    pub fn forget(&mut self, host: SshHost) {
        if host.alias().is_some() && written_by_hand(&host) {
            self.desk.closing = Some(Closing::Forget(host));
        } else {
            let effects = self.desk.forget_host(&host);
            self.apply(effects);
        }
    }
}

pub fn preference_for(cur: &Preferences, control: SettingControl) -> Preferences {
    match control {
        SettingControl::Recall(r) => cur.toggle(r),
        SettingControl::ConfirmClose => cur.toggle_confirm_close(),
        SettingControl::Numbers(c) => cur.with(|n| c.toggle(&mut n.numbering)),
        SettingControl::ClearStartupCommand => cur.with_startup_command(""),
        SettingControl::InstanceTabsFewer => cur.step_instance_tabs(-1),
        SettingControl::InstanceTabsMore => cur.step_instance_tabs(1),
        SettingControl::HistoryFewer => cur.step_history_lines(-1),
        SettingControl::HistoryMore => cur.step_history_lines(1),
        SettingControl::TextSmaller => cur.step_font_size(-1),
        SettingControl::TextBigger => cur.step_font_size(1),
        SettingControl::InterfaceSmaller => cur.step_interface_size(-1),
        SettingControl::InterfaceBigger => cur.step_interface_size(1),
        SettingControl::Language(l) => cur.with(|n| n.language = l),
        SettingControl::PanelSide(s) => cur.with(|n| n.panel_side = s),
        SettingControl::Density(d) => cur.with(|n| n.density = d),
        SettingControl::ClearFolder => cur.with(|n| n.default_folder = None),
        SettingControl::ConfirmPaste => flip(cur, |n| &mut n.confirm_paste),
        SettingControl::DetectLinks => flip(cur, |n| &mut n.detect_links),
        SettingControl::SmoothScroll => flip(cur, |n| &mut n.smooth_scroll),
        SettingControl::Efficiency => flip(cur, |n| &mut n.efficiency),
        SettingControl::RestHiddenTabs => flip(cur, |n| &mut n.rest_hidden_tabs),
        SettingControl::NotifyWaiting => flip(cur, |n| &mut n.notify_waiting),
        SettingControl::ProgramClipboard => flip(cur, |n| &mut n.program_clipboard),
        SettingControl::UpdateOnStart => flip(cur, |n| &mut n.update_on_start),
        SettingControl::KeepRemoteTasks => flip(cur, |n| &mut n.keep_remote_tasks),
        SettingControl::Close
        | SettingControl::Tab(_)
        | SettingControl::StartupCommand
        | SettingControl::HistoryLines
        | SettingControl::DefaultFolder
        | SettingControl::AddHost
        | SettingControl::ExplorerMenu
        | SettingControl::Keys(_)
        | SettingControl::Fill => cur.clone(),
    }
}

fn flip(cur: &Preferences, flag: fn(&mut Preferences) -> &mut bool) -> Preferences {
    cur.with(|n| {
        let field = flag(n);
        *field = !*field;
    })
}
