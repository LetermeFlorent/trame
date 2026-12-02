use trame::geometry::Point;
use trame::text::TextSystem;
use trame::ui::{Density, FrameInput, FrameLayout, Hit, PanelSide, UiMetrics};

use crate::{WIDTH, frame_with_metrics, text_system, workspace};

fn on(panel: PanelSide, density: Density) -> UiMetrics {
    UiMetrics::new(1.0).with_display(panel, density)
}

fn row_height(frame: &FrameLayout) -> f32 {
    frame.sidebar.as_ref().expect("the panel is open").rows[0]
        .rect
        .height
}

fn folded_and_peeked(text: &mut TextSystem, input: &mut FrameInput) -> (FrameLayout, FrameLayout) {
    input.width = 500.0;
    let folded = FrameLayout::compute(text, input);
    input.peek = true;
    (folded, FrameLayout::compute(text, input))
}

#[test]
fn a_right_panel_sits_after_the_terminals() {
    let mut text = text_system();
    let frame = frame_with_metrics(
        &mut text,
        &workspace(),
        on(PanelSide::Right, Density::Compact),
    );
    assert_eq!(frame.side.right(), WIDTH);
    assert_eq!(frame.content.x, 0.0);
    assert!(frame.content.right() <= frame.side.x);
    let sidebar = frame.sidebar.as_ref().expect("the panel is open");
    assert_eq!(sidebar.rect.x, frame.side.x);
    let edge = Point::new(frame.side.x, frame.side.center().y);
    assert_eq!(frame.hit(edge, false), Some(Hit::SidebarEdge));
}

#[test]
fn both_sides_leave_the_terminals_the_same_room() {
    let mut text = text_system();
    let left = frame_with_metrics(
        &mut text,
        &workspace(),
        on(PanelSide::Left, Density::Compact),
    );
    let right = frame_with_metrics(
        &mut text,
        &workspace(),
        on(PanelSide::Right, Density::Compact),
    );
    assert_eq!(left.side.width, right.side.width);
    assert_eq!(left.content.width, right.content.width);
    assert_eq!(left.content.x, right.side.width);
}

#[test]
fn spacious_sets_the_terminal_in_a_rounded_card() {
    let mut text = text_system();
    let compact = frame_with_metrics(
        &mut text,
        &workspace(),
        on(PanelSide::Left, Density::Compact),
    );
    let spacious = frame_with_metrics(
        &mut text,
        &workspace(),
        on(PanelSide::Left, Density::Spacious),
    );
    assert_eq!(row_height(&spacious), row_height(&compact));
    let (flat, card) = (&compact.panes[0], &spacious.panes[0]);
    assert_eq!(flat.radius, 0.0);
    assert_eq!(card.radius, UiMetrics::CARD_RADIUS);
    assert_eq!(
        card.strip.rect.y,
        flat.strip.rect.y + UiMetrics::CARD_MARGIN
    );
    assert_eq!(card.body.x, flat.body.x + UiMetrics::CARD_MARGIN);
    assert_eq!(
        card.body.bottom(),
        flat.body.bottom() - UiMetrics::CARD_MARGIN
    );
}

#[test]
fn compact_keeps_roomy_rows_under_a_lower_tab_bar() {
    let mut text = text_system();
    let frame = frame_with_metrics(
        &mut text,
        &workspace(),
        on(PanelSide::Left, Density::Compact),
    );
    assert_eq!(row_height(&frame), (UiMetrics::SIDEBAR_ROW * 1.25).round());
    assert_eq!(frame.panes[0].strip.rect.height, UiMetrics::COMPACT_TAB_BAR);
}

#[test]
fn a_window_narrower_than_600_folds_the_open_sidebar_to_the_rail() {
    let mut text = text_system();
    let workspace = workspace();
    for scale in [1.0, 2.0] {
        let mut input = crate::input(&workspace, UiMetrics::new(scale));
        input.width = 599.0 * scale;
        let narrow = FrameLayout::compute(&mut text, &input);
        assert!(narrow.sidebar.is_none(), "scale {scale}");
        assert!(narrow.rail.is_some(), "scale {scale}");
        input.width = 600.0 * scale;
        let wide = FrameLayout::compute(&mut text, &input);
        assert!(wide.sidebar.is_some(), "scale {scale}");
    }
}

#[test]
fn a_peeked_sidebar_floats_over_the_terminals_of_a_narrow_window() {
    let mut text = text_system();
    let workspace = workspace();
    let mut input = crate::input(&workspace, UiMetrics::new(1.0));
    let (folded, peeked) = folded_and_peeked(&mut text, &mut input);
    let sidebar = peeked.sidebar.as_ref().expect("the sidebar floats");
    let floating = |frame: &FrameLayout| frame.side.intersect(frame.content).width > 0.0;
    assert!(floating(&peeked) && !floating(&folded));
    assert_eq!(peeked.content, folded.content);
    assert!(sidebar.rect.right() > peeked.content.x);
    let row = sidebar.rows[0].rect.center();
    assert!(row.x > peeked.content.x);
    assert_eq!(peeked.hit(row, false), Some(Hit::Row(sidebar.rows[0].item)));
    input.width = 900.0;
    let wide = FrameLayout::compute(&mut text, &input);
    assert!(!floating(&wide));
}

#[test]
fn releasing_on_a_row_or_pressing_the_terminals_folds_the_overlay_sidebar() {
    let mut text = text_system();
    let workspace = workspace();
    let mut input = crate::input(&workspace, UiMetrics::new(1.0));
    let (folded, peeked) = folded_and_peeked(&mut text, &mut input);
    let sidebar = peeked.sidebar.as_ref().expect("the sidebar floats");
    let row = sidebar.rows[1].rect.center();
    let terminal = Point::new(peeked.side.right() + 40.0, peeked.content.center().y);
    let blank = Point::new(
        row.x,
        sidebar.rows.last().expect("rows").rect.bottom() + 40.0,
    );
    assert!(!peeked.folds_overlay(row, false));
    assert!(peeked.folds_overlay(row, true));
    assert!(peeked.folds_overlay(terminal, false));
    assert!(!peeked.folds_overlay(blank, true));
    assert!(!folded.folds_overlay(terminal, false));
}
