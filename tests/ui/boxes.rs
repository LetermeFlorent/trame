use trame::geometry::{Point, Rect};
use trame::render::Scene;
use trame::theme::Rgba;
use trame::ui::terminal::Ink;
use trame::ui::terminal::boxes::{Pen, draw, is_drawn};

use crate::random::Random;

const DRAWN: std::ops::RangeInclusive<u32> = 0x2500..=0x259F;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
    Fill(Rect, Rgba),
    Border { rect: Rect, width: f32 },
    Line,
    PushClip(Rect),
    PopClip,
}

#[derive(Default)]
struct Recorder(Vec<Op>);

impl Pen for Recorder {
    fn fill(&mut self, rect: Rect, color: Rgba) {
        self.0.push(Op::Fill(rect, color));
    }

    fn border(&mut self, rect: Rect, _: Rgba, _: f32, width: f32) {
        self.0.push(Op::Border { rect, width });
    }

    fn line(&mut self, _: Point, _: Point, _: f32, _: Rgba) {
        self.0.push(Op::Line);
    }

    fn push_clip(&mut self, rect: Rect) {
        self.0.push(Op::PushClip(rect));
    }

    fn pop_clip(&mut self) {
        self.0.push(Op::PopClip);
    }
}

fn cell(width: f32, height: f32, light: f32) -> Ink {
    Ink {
        rect: Rect::new(0.0, 0.0, width, height),
        color: Rgba::hex(0xffffff),
        light,
    }
}

fn ops_in(ch: char, ink: Ink) -> Vec<Op> {
    let mut pen = Recorder::default();
    assert!(draw(&mut pen, ch, ink), "{ch} is left out");
    pen.0
}

fn ops(ch: char) -> Vec<Op> {
    ops_in(ch, cell(8.0, 17.0, 1.0))
}

fn fills_in(ch: char, ink: Ink) -> Vec<Rect> {
    let only = |op| match op {
        Op::Fill(rect, _) => Some(rect),
        _ => None,
    };
    ops_in(ch, ink).into_iter().filter_map(only).collect()
}

fn fills(ch: char) -> Vec<Rect> {
    fills_in(ch, cell(8.0, 17.0, 1.0))
}

fn drawn() -> impl Iterator<Item = char> {
    DRAWN.filter_map(char::from_u32)
}

#[test]
fn every_box_and_block_character_is_drawn() {
    for ch in drawn() {
        assert!(is_drawn(ch));
        assert!(!ops(ch).is_empty(), "{ch} draws nothing");
        let mut scene = Scene::new(8.0, 17.0);
        assert!(draw(&mut scene, ch, cell(8.0, 17.0, 1.0)));
        assert!(!scene.quads().is_empty(), "{ch} leaves the scene empty");
    }
}

#[test]
fn other_characters_are_left_to_the_font() {
    for ch in ['a', ' ', '\0', '\u{24FF}', '\u{25A0}', '\u{10FFFF}'] {
        let mut pen = Recorder::default();
        assert!(!draw(&mut pen, ch, cell(8.0, 17.0, 1.0)));
        assert!(!is_drawn(ch));
        assert!(pen.0.is_empty());
    }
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
    let rects = fills_in('─', cell(9.0, 20.0, 1.0));
    assert!(rects.iter().all(|rect| rect.y == 10.0));
}

#[test]
fn double_lines_draw_two_strokes_per_arm() {
    assert_eq!(fills('═').len(), 4);
    assert_eq!(fills('╬').len(), 8);
    assert_eq!(fills('┼').len(), 4);
}

#[test]
fn blocks_fill_their_part_of_the_cell() {
    assert_eq!(fills('█'), [Rect::new(0.0, 0.0, 8.0, 17.0)]);
    assert_eq!(fills('▀'), [Rect::new(0.0, 0.0, 8.0, 9.0)]);
    assert_eq!(fills('▌'), [Rect::new(0.0, 0.0, 4.0, 17.0)]);
    assert_eq!(fills('▚').len(), 2);
}

#[test]
fn shades_fade_the_color() {
    let alphas = ['░', '▒', '▓'].map(|ch| match ops(ch)[0] {
        Op::Fill(_, color) => color.a,
        _ => unreachable!(),
    });
    assert_eq!(alphas, [0.25, 0.5, 0.75]);
}

#[test]
fn arcs_are_clipped_borders_and_diagonals_are_lines() {
    let arc = ops('╭');
    assert!(matches!(
        arc[..],
        [Op::PushClip(_), Op::Border { .. }, Op::PopClip]
    ));
    let lines = ops('╳').into_iter().filter(|op| *op == Op::Line).count();
    assert_eq!(lines, 2);
}

#[test]
fn dashes_leave_gaps() {
    assert_eq!(fills('┄').len(), 3);
    assert_eq!(fills('┈').len(), 4);
    assert_eq!(fills('╌').len(), 2);
}

fn any_cell(random: &mut Random) -> Ink {
    let mut size = |low: usize, reach: usize| (low + random.below(reach)) as f32;
    cell(size(8, 40), size(8, 80), size(1, 4))
}

#[test]
fn round_corners_continue_the_straight_lines() {
    let mut random = Random::from_clock();
    let seed = random.seed;
    for _ in 0..2_000 {
        let ink = any_cell(&mut random);
        let (across, down) = (fills_in('─', ink)[0], fills_in('│', ink)[0]);
        for ch in ['╭', '╮', '╯', '╰'] {
            let Op::Border { rect, width: thick } = ops_in(ch, ink)[1] else {
                panic!("{ch} is not a border");
            };
            assert_eq!(thick, ink.light);
            let top = match ch {
                '╭' | '╮' => rect.y,
                _ => rect.bottom() - thick,
            };
            let left = match ch {
                '╭' | '╰' => rect.x,
                _ => rect.right() - thick,
            };
            let met = (down.x, across.y);
            assert_eq!((left, top), met, "seed {seed}: {ch} in {ink:?}");
        }
    }
}

#[test]
fn dashes_continue_the_straight_lines() {
    let mut random = Random::from_clock();
    let seed = random.seed;
    let across = [('┄', '─'), ('┅', '━'), ('┈', '─'), ('╍', '━')];
    let down = [('┆', '│'), ('┇', '┃'), ('┊', '│'), ('╏', '┃')];
    for _ in 0..2_000 {
        let ink = any_cell(&mut random);
        let check = |(dashes, line): (char, char), side: fn(Rect) -> (f32, f32)| {
            let line = side(fills_in(line, ink)[0]);
            let same = fills_in(dashes, ink).into_iter().all(|d| side(d) == line);
            assert!(same, "seed {seed}: {dashes} in {ink:?}");
        };
        for pair in across {
            check(pair, |r| (r.y, r.height));
        }
        for pair in down {
            check(pair, |r| (r.x, r.width));
        }
    }
}

#[test]
fn nothing_is_filled_outside_the_cell() {
    let mut random = Random::from_clock();
    for _ in 0..500 {
        let ink = Ink {
            rect: Rect::new(
                random.below(3_000) as f32,
                random.below(2_000) as f32,
                (8 + random.below(60)) as f32,
                (12 + random.below(90)) as f32,
            ),
            color: Rgba::hex(0xffffff),
            light: 1.0,
        };
        for ch in drawn() {
            let mut clips = 0;
            for op in ops_in(ch, ink) {
                match op {
                    Op::Fill(rect, _) => assert_eq!(rect.union(ink.rect), ink.rect, "{ch} {ink:?}"),
                    Op::PushClip(rect) => {
                        assert_eq!(rect, ink.rect);
                        clips += 1;
                    }
                    Op::PopClip => clips -= 1,
                    Op::Border { .. } | Op::Line => assert_eq!(clips, 1, "{ch} is not clipped"),
                }
            }
            assert_eq!(clips, 0, "{ch} leaves a clip behind");
        }
    }
}
