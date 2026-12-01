use super::*;

fn cell() -> Ink {
    Ink {
        rect: Rect::new(0.0, 0.0, 8.0, 17.0),
        color: Rgba::hex(0xffffff),
        light: 1.0,
    }
}

fn ops(ch: char) -> Vec<Op> {
    let mut sink = Sink::default();
    assert!(draw(&mut sink, ch, cell()));
    sink.ops
}

fn fills(ch: char) -> Vec<Rect> {
    ops(ch)
        .into_iter()
        .filter_map(|op| match op {
            Op::Fill(rect, _) => Some(rect),
            _ => None,
        })
        .collect()
}

#[test]
fn every_box_and_block_character_is_drawn() {
    for code in 0x2500..=0x259F {
        let ch = char::from_u32(code).unwrap();
        assert!(is_drawn(ch));
        assert!(!ops(ch).is_empty(), "{ch} draws nothing");
    }
}

#[test]
fn other_characters_are_left_to_the_font() {
    let mut sink = Sink::default();
    assert!(!draw(&mut sink, 'a', cell()));
    assert!(!is_drawn('a'));
    assert!(sink.ops.is_empty());
}

#[test]
fn straight_lines_span_the_whole_cell() {
    let rects = fills('─');
    let left = rects.iter().map(|rect| rect.x).fold(f32::MAX, f32::min);
    let right = rects.iter().map(Rect::right).fold(0.0, f32::max);
    assert_eq!((left, right), (0.0, 8.0));
}

#[test]
fn light_lines_sit_on_the_cell_half_like_vte() {
    let mut sink = Sink::default();
    let ink = Ink {
        rect: Rect::new(0.0, 0.0, 9.0, 20.0),
        ..cell()
    };
    assert!(draw(&mut sink, '─', ink));
    assert!(sink.ops.iter().all(|op| match op {
        Op::Fill(rect, _) => rect.y == 10.0,
        _ => true,
    }));
}

#[test]
fn double_lines_draw_two_strokes_per_arm() {
    assert_eq!(fills('═').len(), 4);
    assert_eq!(fills('╬').len(), 8);
    assert_eq!(fills('┼').len(), 4);
}

#[test]
fn blocks_fill_their_part_of_the_cell() {
    assert_eq!(fills('█'), vec![Rect::new(0.0, 0.0, 8.0, 17.0)]);
    assert_eq!(fills('▀'), vec![Rect::new(0.0, 0.0, 8.0, 9.0)]);
    assert_eq!(fills('▌'), vec![Rect::new(0.0, 0.0, 4.0, 17.0)]);
    assert_eq!(fills('▚').len(), 2);
}

#[test]
fn shades_fade_the_color() {
    let alphas: Vec<f32> = ['░', '▒', '▓']
        .into_iter()
        .map(|ch| match ops(ch)[0] {
            Op::Fill(_, color) => color.a,
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(alphas, vec![0.25, 0.5, 0.75]);
}

#[test]
fn arcs_are_clipped_borders_and_diagonals_are_lines() {
    let arc = ops('╭');
    assert!(matches!(arc[0], Op::PushClip(_)));
    assert!(matches!(arc[1], Op::Border { .. }));
    assert_eq!(arc[2], Op::PopClip);
    let cross = ops('╳');
    assert_eq!(
        cross
            .iter()
            .filter(|op| matches!(op, Op::Line { .. }))
            .count(),
        2
    );
}

#[test]
fn dashes_leave_gaps() {
    assert_eq!(fills('┄').len(), 3);
    assert_eq!(fills('┈').len(), 4);
    assert_eq!(fills('╌').len(), 2);
}
