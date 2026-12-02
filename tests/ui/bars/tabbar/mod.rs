mod marks;
mod widths;

use trame::geometry::Rect;
use trame::render::{Quad, Scene};
use trame::session::SessionId;
use trame::text::TextSystem;
use trame::theme::{Appearance, Rgba, Swatch, Theme};
use trame::ui::chrome::draw_chrome;
use trame::ui::{Density, FrameLayout, PanelSide, UiMetrics};
use trame::workspace::Workspace;

use super::painted_at;
use crate::paint::{Look, paint_with};
use crate::{frame, frame_with_metrics, text_system, workspace};

const EPSILON: f32 = 0.01;

fn coloured(first: Option<Swatch>, second: Option<Swatch>) -> Workspace {
    let mut workspace = workspace();
    workspace.set_tab_color(SessionId(1), first);
    workspace.set_tab_color(SessionId(2), second);
    workspace
}

fn paint(text: &mut TextSystem, frame: &FrameLayout, theme: &Theme) -> Scene {
    paint_with(text, frame, Look::still(theme), draw_chrome)
}

fn rect_of(quad: &Quad) -> Rect {
    let [x, y, width, height] = quad.rect;
    Rect::new(x, y, width, height)
}

fn line_over(scene: &Scene, tab: Rect, color: Rgba) -> Option<Rect> {
    scene
        .quads()
        .iter()
        .filter(|quad| quad.color == color.to_array())
        .map(rect_of)
        .find(|line| {
            (tab.y..=tab.y + 1.0 + EPSILON).contains(&line.y)
                && line.x >= tab.x
                && line.right() <= tab.right() + EPSILON
        })
}

#[test]
fn a_coloured_tab_keeps_its_line_when_another_tab_is_open() {
    let mut text = text_system();
    let theme = Theme::new(Appearance::Dark);
    let frame = frame(&mut text, &coloured(Some(Swatch::Blue), None));
    let scene = paint(&mut text, &frame, &theme);
    let tabs = &frame.panes[0].strip.tabs;
    assert!(!tabs[0].active);
    assert!(line_over(&scene, tabs[0].rect, theme.swatch(Swatch::Blue)).is_some());
    assert!(!painted_at(
        &scene,
        tabs[0].rect,
        theme.swatch_tint(Swatch::Blue)
    ));
}

#[test]
fn the_open_coloured_tab_is_filled_with_its_tint() {
    let mut text = text_system();
    let theme = Theme::new(Appearance::Dark);
    let frame = frame(&mut text, &coloured(None, Some(Swatch::Green)));
    let scene = paint(&mut text, &frame, &theme);
    let tab = &frame.panes[0].strip.tabs[1];
    assert!(tab.active && frame.panes[0].focused);
    assert!(painted_at(
        &scene,
        tab.rect,
        theme.swatch_tint(Swatch::Green)
    ));
    assert!(line_over(&scene, tab.rect, theme.swatch(Swatch::Green)).is_some());
}

#[test]
fn a_plain_tab_is_outlined_only_once_it_is_open() {
    let mut text = text_system();
    let theme = Theme::new(Appearance::Dark);
    let frame = frame(&mut text, &coloured(None, None));
    let scene = paint(&mut text, &frame, &theme);
    let tabs = &frame.panes[0].strip.tabs;
    assert!(line_over(&scene, tabs[0].rect, theme.accent).is_none());
    let outline = line_over(&scene, tabs[1].rect, theme.accent).expect("an outline");
    assert_eq!(outline.x, tabs[1].rect.x);
    assert!((outline.right() - tabs[1].rect.right()).abs() < EPSILON);
    assert!(outline.bottom() >= tabs[1].rect.bottom());
}

#[test]
fn the_first_rounded_tab_keeps_its_left_outline_clear_of_the_card_edge() {
    let mut text = text_system();
    let theme = Theme::new(Appearance::Dark);
    let metrics = UiMetrics::new(1.0).with_display(PanelSide::Left, Density::Spacious);
    let mut workspace = workspace();
    workspace.activate_tab(SessionId(1));
    let frame = frame_with_metrics(&mut text, &workspace, metrics);
    let scene = paint(&mut text, &frame, &theme);
    let pane = &frame.panes[0];
    assert!(pane.radius > 0.0);
    let first = pane.strip.tabs[0].rect;
    let outline = line_over(&scene, first, theme.accent).expect("an outline");
    assert_eq!(outline.x, first.x + metrics.line());
    assert!((outline.right() - first.right()).abs() < EPSILON);
}

#[test]
fn a_rounded_tab_keeps_its_colour_line_off_the_corners() {
    let mut text = text_system();
    let theme = Theme::new(Appearance::Dark);
    let metrics = UiMetrics::new(1.0).with_display(PanelSide::Left, Density::Spacious);
    let workspace = coloured(Some(Swatch::Blue), Some(Swatch::Green));
    let frame = frame_with_metrics(&mut text, &workspace, metrics);
    let scene = paint(&mut text, &frame, &theme);
    let pane = &frame.panes[0];
    assert!(pane.radius > 0.0);
    for (tab, swatch) in pane.strip.tabs.iter().zip([Swatch::Blue, Swatch::Green]) {
        let line = line_over(&scene, tab.rect, theme.swatch(swatch)).expect("a colour line");
        assert!(line.x >= tab.rect.x + pane.radius);
        assert!(line.right() <= tab.rect.right() - pane.radius + EPSILON);
    }
}
