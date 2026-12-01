use winit::keyboard::{Key, ModifiersState, NamedKey};

use trame::geometry::Point;
use trame::locale::Language;
use trame::session::SessionId;
use trame::text::{DEFAULT_LINE_HEIGHT, TextSystem};
use trame::ui::{FrameInput, FrameLayout, UiMetrics};
use trame::workspace::Workspace;

use super::{key_opens, key_spot, step};

#[test]
fn arrows_wrap_around_the_rows_and_start_on_the_first() {
    assert_eq!(step(None, false, 3), Some(0));
    assert_eq!(step(None, true, 3), Some(0));
    assert_eq!(step(Some(2), false, 3), Some(0));
    assert_eq!(step(Some(0), true, 3), Some(2));
    assert_eq!(step(Some(1), false, 0), None);
}

#[test]
fn the_menu_key_is_left_alone_while_a_rename_or_the_settings_are_open() {
    let menu = Key::Named(NamedKey::ContextMenu);
    let none = ModifiersState::empty();
    assert!(key_opens(&menu, none, false));
    assert!(!key_opens(&menu, none, true));
    let f10 = Key::Named(NamedKey::F10);
    assert!(!key_opens(&f10, ModifiersState::SHIFT, true));
}

#[test]
fn a_menu_opened_by_key_without_a_laid_out_tab_hangs_under_the_strip() {
    let mut text = TextSystem::new(14.0, DEFAULT_LINE_HEIGHT).expect("font");
    let mut workspace = Workspace::new();
    workspace.add_instance(None, SessionId(1));
    let title = |_: SessionId| String::new();
    let input = FrameInput {
        workspace: &workspace,
        width: 1000.0,
        height: 700.0,
        metrics: UiMetrics::new(1.0),
        maximized: false,
        fullscreen: false,
        title: &title,
        folder: None,
        update: None,
        unsaved: false,
        update_failed: false,
        strings: Language::English.strings(),
        peek: false,
    };
    let mut pane = FrameLayout::compute(&mut text, &input).panes.remove(0);
    pane.strip.tabs.clear();
    let strip = pane.strip.rect;
    assert_eq!(
        key_spot(&pane),
        Some((SessionId(1), Point::new(strip.x, strip.bottom())))
    );
}
