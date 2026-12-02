use super::*;

#[test]
fn motion_extends_drags_reports_held_and_any_motion_once_per_cell() {
    let drag = PointerState {
        dragging: true,
        last_cell: Some((0, 0)),
        ..PointerState::default()
    };
    assert_eq!(
        motion_step(&drag, (30, 99), false),
        MotionStep::Extend((30, 99))
    );
    assert_eq!(motion_step(&drag, (0, 0), false), MotionStep::Hover);
    let held = PointerState {
        reported_button: Some(MouseButton::Left),
        ..PointerState::default()
    };
    assert_eq!(
        motion_step(&held, (1, 2), false),
        MotionStep::Report(Some(MouseButton::Left), (1, 2))
    );
    let idle = PointerState::default();
    assert_eq!(
        motion_step(&idle, (1, 2), true),
        MotionStep::Report(None, (1, 2))
    );
    assert_eq!(motion_step(&idle, (1, 2), false), MotionStep::Hover);
}

#[test]
fn leaving_forgets_the_hover_cell_but_not_a_held_one() {
    let hovered = PointerState {
        last_cell: Some((3, 4)),
        position: Some((1.0, 1.0)),
        ..PointerState::default()
    };
    let gone = left(hovered);
    assert_eq!((gone.position, gone.last_cell), (None, None));
    let held = PointerState {
        reported_button: Some(MouseButton::Left),
        ..hovered
    };
    assert_eq!(left(held).last_cell, Some((3, 4)));
    let drag = PointerState {
        dragging: true,
        ..hovered
    };
    assert_eq!(left(drag).last_cell, Some((3, 4)));
}
