use serde_json::{Value, json};
use trame::display::{MAX_TERMINAL_FONT_SIZE, MIN_TERMINAL_FONT_SIZE};
use trame::desk::{Confirm, Desk, Effect, Effects, Grids};
use trame::input::{ACTIONS, Command};
use trame::locale::Strings;
use trame::session::{SessionEvent, SessionId};
use trame::theme::Rgba;
use trame::ui::SidebarMode;

const APP_MENU: [Command; 4] = [
    Command::NewInstance,
    Command::NextInstance,
    Command::PreviousInstance,
    Command::ToggleSidebar,
];
const TAB_MENU: [Command; 6] = [
    Command::NewTab,
    Command::NextTab,
    Command::PreviousTab,
    Command::SplitRight,
    Command::SplitDown,
    Command::CloseTab,
];
const DISPLAY_MENU: [Command; 3] = [Command::FontBigger, Command::FontSmaller, Command::FontReset];

pub fn command_at(index: i32) -> Option<Command> {
    ACTIONS.get(usize::try_from(index).ok()?).copied()
}

pub fn menus(strings: &Strings) -> String {
    let menu = |title: &str, commands: &[Command]| {
        let items: Vec<Value> = commands
            .iter()
            .filter_map(|command| {
                let index = index_of(*command)?;
                let label = strings.keys.actions.get(index)?;
                Some(json!({ "label": label, "index": index }))
            })
            .collect();
        json!({ "title": title, "items": items })
    };
    json!([
        menu(env!("CARGO_PKG_NAME"), &APP_MENU),
        menu(strings.terminals, &TAB_MENU),
        menu(strings.display, &DISPLAY_MENU),
    ])
    .to_string()
}

pub fn snapshot(desk: &Desk, quit: bool) -> String {
    let workspace = &desk.workspace;
    let instances: Vec<Value> = workspace
        .instances
        .iter()
        .map(|instance| {
            let name = instance.shown_name(desk.strings.instance_name);
            let (fill, ink) = instance
                .color
                .map(|swatch| {
                    let fill = desk.theme.swatch(swatch);
                    (hex(fill), hex(fill.ink()))
                })
                .unwrap_or_default();
            json!({
                "id": instance.id.0,
                "name": name,
                "letter": name.chars().next().map(|c| c.to_uppercase().to_string()),
                "count": instance.tab_count(),
                "fill": fill,
                "ink": ink,
            })
        })
        .collect();
    let pane = workspace.active_instance().and_then(|i| i.active());
    let current = pane.and_then(|pane| pane.active_tab());
    let tabs: Vec<Value> = pane
        .map(|pane| pane.tabs.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|&id| {
            json!({
                "id": id.0,
                "title": title(desk, id),
                "working": desk.sessions.working(id),
                "current": Some(id) == current,
            })
        })
        .collect();
    let title = workspace
        .active_instance()
        .map(|i| i.shown_name(desk.strings.instance_name).into_owned());
    json!({
        "title": title,
        "instances": instances,
        "active": workspace.active,
        "tabs": tabs,
        "sidebar": sidebar(workspace.sidebar),
        "question": question(desk),
        "cancel": desk.strings.cancel,
        "closeLabel": desk.strings.close,
        "prefs": prefs(desk),
        "labels": labels(desk.strings),
        "newTab": index_of(Command::NewTab),
        "newInstance": index_of(Command::NewInstance),
        "quit": quit,
    })
    .to_string()
}

pub fn handle(desk: &mut Desk, event: SessionEvent) -> Effects {
    match event {
        SessionEvent::Output(id) => {
            desk.power.output(id, desk.sessions.resting(id));
            desk.sessions.output(id);
            desk.sessions.notice_exit(id);
            Effects::default()
        }
        SessionEvent::Exited(id) => desk.shell_exited(false, id),
    }
}

pub fn apply(desk: &mut Desk, effects: Effects, grids: &Grids) {
    for effect in effects {
        match effect {
            Effect::StartQueued => desk.start_queued(grids),
            Effect::StartShown => {
                desk.start_shown(grids);
            }
            Effect::Redraw
            | Effect::Relayout
            | Effect::Changed
            | Effect::Rescale
            | Effect::Animate
            | Effect::Raise
            | Effect::Typed(_)
            | Effect::HostsChanged => {}
        }
    }
}

fn title(desk: &Desk, id: SessionId) -> String {
    match desk.workspace.tab_name(id) {
        Some(name) => name.to_owned(),
        None => desk.sessions.label(id),
    }
}

fn index_of(command: Command) -> Option<usize> {
    ACTIONS.iter().position(|known| *known == command)
}

fn sidebar(mode: SidebarMode) -> &'static str {
    match mode {
        SidebarMode::Open => "open",
        SidebarMode::Rail => "rail",
        SidebarMode::Hidden => "hidden",
    }
}

fn prefs(desk: &Desk) -> Value {
    let prefs = &desk.preferences;
    json!({
        "fontSize": prefs.font_size,
        "fontMin": MIN_TERMINAL_FONT_SIZE,
        "fontMax": MAX_TERMINAL_FONT_SIZE,
        "detectLinks": prefs.detect_links,
        "smoothScroll": prefs.smooth_scroll,
        "confirmClose": prefs.confirm_close,
    })
}

fn labels(strings: &Strings) -> Value {
    json!({
        "settings": strings.settings,
        "rename": strings.rename,
        "apply": strings.apply,
        "textSize": strings.text_size,
        "detectLinks": strings.detect_links,
        "smoothScroll": strings.smooth_scroll,
        "confirmClose": strings.confirm_close,
    })
}

fn question(desk: &Desk) -> Value {
    let Some(question) = desk.question() else {
        return Value::Null;
    };
    let strings = desk.strings;
    let confirm = match question.confirm {
        Confirm::Close => strings.close,
        Confirm::Restart => strings.restart,
        Confirm::Remove => strings.remove,
        Confirm::Paste => strings.paste,
    };
    json!({ "title": question.title, "body": question.body, "confirm": confirm })
}

fn hex(color: Rgba) -> String {
    let [r, g, b] = color.to_rgb8();
    format!("#{r:02x}{g:02x}{b:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use trame::desk::{DeskSetup, Placement};
    use trame::host::persist::Role;
    use trame::preferences::Preferences;
    use trame::theme::Appearance;

    fn desk() -> Desk {
        Desk::new(DeskSetup {
            preferences: Preferences::default(),
            slot: Role::Guest.slot(0),
            notifier: std::sync::Arc::new(|_| {}),
            appearance: Appearance::Dark,
            icon_dir: None,
        })
    }

    #[test]
    fn instances_and_tabs_follow_the_desk() {
        let mut desk = desk();
        let effects = desk.open(Placement::Instance);
        apply(&mut desk, effects, &Grids::default());
        let effects = desk.open(Placement::Tab);
        apply(&mut desk, effects, &Grids::default());
        let state: Value = serde_json::from_str(&snapshot(&desk, false)).unwrap();
        assert_eq!(state["instances"].as_array().unwrap().len(), 1);
        assert_eq!(state["tabs"].as_array().unwrap().len(), 2);
        assert_eq!(state["sidebar"], "open");
    }

    #[test]
    fn snapshot_carries_preferences_and_labels() {
        let desk = desk();
        let state: Value = serde_json::from_str(&snapshot(&desk, false)).unwrap();
        assert_eq!(state["prefs"]["detectLinks"], desk.preferences.detect_links);
        assert_eq!(state["labels"]["settings"], desk.strings.settings);
    }

    #[test]
    fn menus_hold_labelled_commands() {
        let strings = trame::locale::Language::English.strings();
        let menus: Value = serde_json::from_str(&menus(strings)).unwrap();
        assert_eq!(menus.as_array().unwrap().len(), 3);
        assert_eq!(menus[0]["items"][0]["label"], "New instance");
    }

    #[test]
    fn unknown_command_index_is_refused() {
        assert!(command_at(-1).is_none());
        assert!(command_at(ACTIONS.len() as i32).is_none());
        assert_eq!(command_at(0), Some(Command::NewTab));
    }
}
