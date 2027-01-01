use trame::geometry::{Point, Rect};
use trame::input::TextField;
use trame::session::SessionId;
use trame::text::TextSystem;
use trame::ui::frame::{FindPart, FinderFrame, FinderRequest};
use trame::ui::{FrameLayout, Hit, UiMetrics};
use trame::workspace::Edge;

use crate::random::Random;
use crate::{input, text_system, workspace};

const RUNS: usize = 300;

fn placed(text: &mut TextSystem, size: (f32, f32), scale: f32, field: &TextField) -> FrameLayout {
    let mut workspace = workspace();
    workspace.split_active(SessionId(9), Edge::Right);
    let mut input = input(&workspace, UiMetrics::new(scale));
    (input.width, input.height) = size;
    let mut frame = FrameLayout::compute(text, &input);
    let request = FinderRequest {
        field,
        typing: true,
        hint: "Find",
        count: "12 / 340",
        found: true,
    };
    frame.place_finder(text, &request);
    frame
}

fn buttons(finder: &FinderFrame) -> [(Rect, FindPart); 3] {
    [
        (finder.older, FindPart::Older),
        (finder.newer, FindPart::Newer),
        (finder.close, FindPart::Close),
    ]
}

fn holds(outer: Rect, inner: Rect) -> bool {
    inner.x >= outer.x - 0.5
        && inner.y >= outer.y - 0.5
        && inner.right() <= outer.right() + 0.5
        && inner.bottom() <= outer.bottom() + 0.5
}

#[test]
fn the_bar_sits_on_the_focused_terminal_and_each_part_answers() {
    let mut text = text_system();
    let frame = placed(&mut text, (1200.0, 700.0), 1.0, &TextField::new("word"));
    let finder = frame.finder.as_ref().expect("the bar is placed");
    let pane = frame
        .panes
        .iter()
        .find(|pane| pane.focused)
        .expect("a pane");
    assert!(holds(pane.body, finder.rect));
    assert!(finder.count.is_some());
    assert!(finder.hint.is_none());
    for (rect, part) in buttons(finder) {
        assert_eq!(frame.hit(rect.center(), false), Some(Hit::Find(part)));
    }
    let field = finder.field.rect.center();
    assert_eq!(frame.hit(field, false), Some(Hit::Find(FindPart::Field)));
    let edge = Point::new(finder.rect.x + 1.0, finder.rect.y + 1.0);
    assert_eq!(frame.hit(edge, false), Some(Hit::Find(FindPart::Bar)));
    let below = Point::new(field.x, finder.rect.bottom() + 4.0);
    assert_eq!(frame.hit(below, false), Some(Hit::Terminal(pane.id)));
}

#[test]
fn an_empty_field_shows_its_hint() {
    let mut text = text_system();
    let frame = placed(&mut text, (1200.0, 700.0), 1.0, &TextField::new(""));
    assert!(frame.finder.expect("the bar is placed").hint.is_some());
}

#[test]
fn the_parts_never_overlap_nor_leave_the_bar_whatever_the_window() {
    let mut text = text_system();
    let mut random = Random::from_clock();
    for run in 0..RUNS {
        let size = (
            320.0 + random.below(2400) as f32,
            240.0 + random.below(1200) as f32,
        );
        let scale = [1.0, 1.25, 1.5, 2.0][random.below(4)];
        let field = TextField::new(&"w\u{e9}\u{1f600} ".repeat(random.below(40)));
        let frame = placed(&mut text, size, scale, &field);
        let finder = frame.finder.as_ref().expect("the bar is placed");
        let note = format!("seed {} run {run} {size:?} x{scale}", random.seed);
        let count = finder.count.as_ref().map(|(_, rect)| *rect);
        let mut parts = vec![finder.field.rect];
        parts.extend(count);
        parts.extend(buttons(finder).map(|(rect, _)| rect));
        for pair in parts.windows(2) {
            assert!(pair[0].right() <= pair[1].x + 0.5, "{note}");
        }
        for part in parts {
            assert!(
                holds(finder.rect, part),
                "{note}: {part:?} in {:?}",
                finder.rect
            );
        }
    }
}
