use trame::render::Scene;
use trame::session::SessionId;
use trame::theme::{Appearance, Rgba, Theme};
use trame::ui::FrameLayout;
use trame::ui::frame::{SidebarItem, SidebarRow};
use trame::workspace::Workspace;

use super::{paint, rect_of};
use crate::{frame, text_system, workspace};

fn instance_row<'a>(frame: &'a FrameLayout, workspace: &Workspace) -> &'a SidebarRow {
    let sidebar = frame.sidebar.as_ref().expect("a sidebar");
    let instance = SidebarItem::Instance(workspace.instances[0].id);
    sidebar
        .rows
        .iter()
        .find(|row| row.item == instance)
        .expect("the instance row")
}

#[test]
fn a_working_tab_marks_its_own_tab_and_its_instance() {
    let mut text = text_system();
    let workspace = workspace();
    let mut frame = frame(&mut text, &workspace);
    assert!(!frame.shows_work());
    frame.mark_working(&workspace, |id| id == SessionId(1));
    let tabs = &frame.panes[0].strip.tabs;
    assert!(tabs[0].working && !tabs[1].working);
    assert!(instance_row(&frame, &workspace).working);
    assert!(frame.shows_work());
}

#[test]
fn a_tab_waiting_for_its_shell_is_underlined_in_the_accent() {
    let mut text = text_system();
    let theme = Theme::new(Appearance::Dark);
    let workspace = workspace();
    let mut frame = frame(&mut text, &workspace);
    let waiting = frame.panes[0].strip.tabs[1].clone();
    let underlined = |scene: &Scene| {
        scene.quads().iter().any(|quad| {
            let rect = rect_of(quad);
            quad.color == theme.accent.to_array()
                && rect.y >= waiting.rect.center().y
                && rect.x >= waiting.label_x
                && rect.right() <= waiting.close.x
        })
    };
    assert!(!underlined(&paint(&mut text, &frame, &theme)));
    frame.mark_waiting(&workspace, |id| id == waiting.id);
    let tabs = &frame.panes[0].strip.tabs;
    assert!(!tabs[0].waiting && tabs[1].waiting);
    assert!(instance_row(&frame, &workspace).waiting);
    assert!(underlined(&paint(&mut text, &frame, &theme)));
}

#[test]
fn a_working_tab_weaves_the_logo_in_place_of_its_close_button() {
    let mut text = text_system();
    let theme = Theme::new(Appearance::Dark);
    let workspace = workspace();
    let mut frame = frame(&mut text, &workspace);
    let close = frame.panes[0].strip.tabs[0].close;
    let woven = |scene: &Scene| {
        scene.quads().iter().any(|quad| {
            let rect = rect_of(quad);
            quad.color[..3] == Rgba::WHITE.to_array()[..3] && !rect.intersect(close).is_empty()
        })
    };
    assert!(!woven(&paint(&mut text, &frame, &theme)));
    frame.mark_working(&workspace, |id| id == SessionId(1));
    assert!(woven(&paint(&mut text, &frame, &theme)));
}
