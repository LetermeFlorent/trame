use trame::workspace::{Axis, Node, PaneId};

use super::flexes::{set_share, structure};

#[test]
fn share_moves_first_flex_and_scales_the_rest() {
    let mut flexes = vec![1.0, 1.0, 2.0];
    let mut pinned = Vec::new();
    set_share(&mut flexes, &mut pinned, 0, 0.5);
    assert_eq!(flexes, vec![2.0, 2.0 / 3.0, 4.0 / 3.0]);
    assert_eq!(pinned, vec![true, true, false]);
    set_share(&mut flexes, &mut pinned, 2, 0.5);
    assert_eq!(flexes, vec![2.0, 2.0 / 3.0, 4.0 / 3.0]);
}

#[test]
fn structure_ignores_flexes() {
    let split = |flexes: Vec<f32>| Node::Split {
        axis: Axis::Row,
        children: vec![Node::Pane(PaneId(1)), Node::Pane(PaneId(2))],
        flexes,
        pinned: vec![true, true],
    };
    let wide = structure(&split(vec![1.0, 3.0]));
    assert_eq!(wide, structure(&split(vec![2.0, 2.0])));
    assert_ne!(wide, structure(&Node::Pane(PaneId(1))));
}
