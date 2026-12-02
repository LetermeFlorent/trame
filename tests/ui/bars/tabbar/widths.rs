use trame::session::SessionId;
use trame::text::TextSystem;
use trame::ui::{FrameInput, FrameLayout, Motion, UiMetrics};
use trame::workspace::Workspace;

use crate::{frame_with_metrics, input, text_system, workspace};

#[test]
fn the_bar_buttons_keep_room_above_and_below() {
    let mut text = text_system();
    let workspace = workspace();
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let frame = frame_with_metrics(&mut text, &workspace, UiMetrics::new(scale));
        let strip = &frame.panes[0].strip;
        for button in [strip.new_tab, strip.split] {
            let above = button.y - strip.rect.y;
            let below = strip.rect.bottom() - button.bottom();
            assert!(above >= 1.0 && below >= 1.0, "{scale}: {above} {below}");
            assert!((above - below).abs() <= 1.0, "{scale}: {above} {below}");
        }
    }
}

#[test]
fn even_tabs_take_the_width_of_the_longest_name_until_toggled_back() {
    let mut text = text_system();
    let mut workspace = workspace();
    let title = |id: SessionId| match id.0 {
        2 => "a much longer tab name".to_owned(),
        _ => "pwsh".to_owned(),
    };
    let widths = |workspace: &Workspace, text: &mut TextSystem| {
        let input = FrameInput {
            title: &title,
            ..input(workspace, UiMetrics::new(1.0))
        };
        let frame = FrameLayout::compute_with(text, &input, &mut Motion::default());
        let tabs = &frame.panes[0].strip.tabs;
        (tabs[0].rect.width, tabs[1].rect.width)
    };
    let (short, long) = widths(&workspace, &mut text);
    assert!(short < long);
    workspace.toggle_even_tabs(SessionId(1));
    assert_eq!(widths(&workspace, &mut text), (long, long));
    workspace.toggle_even_tabs(SessionId(2));
    assert_eq!(widths(&workspace, &mut text), (short, long));
}
