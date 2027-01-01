use trame::term::{CursorShape, Highlights, SelectionKind, Step, Terminal};
use trame::ui::terminal::CursorPlace;
use trame::ui::terminal::links::{LinkKind, LinkSpan};

use super::super::key;
use crate::gnome::view::paint::strips::RowCells;
use crate::random::Random;

const ROWS: usize = 6;
const COLS: usize = 24;
const PIECES: [&str; 10] = [
    "a",
    "Z",
    " ",
    "é",
    "漢",
    "e\u{301}",
    "\x1b[1m",
    "\x1b[31m",
    "\x1b[48;5;24m",
    "\x1b[0m",
];

fn random_text(random: &mut Random) -> String {
    (0..random.below(200))
        .map(|_| PIECES[random.below(PIECES.len())])
        .collect()
}

fn showing(text: &str) -> Terminal {
    let mut terminal = Terminal::new(ROWS, COLS, 0);
    terminal.feed(b"\x1b[?7l");
    terminal.feed(text.as_bytes());
    terminal
}

fn keys(terminal: &Terminal, links: &[LinkSpan], block: Option<CursorPlace>) -> Vec<u64> {
    let grid = terminal.screen().grid();
    let found = Highlights::of(terminal.screen(), 0..ROWS as isize);
    let rows = (0..ROWS as isize).map(|row| {
        let item = RowCells {
            row,
            y: 0.0,
            cells: grid.view_row(row).expect("a row").cells(),
        };
        let links: Vec<LinkSpan> = links.iter().filter(|l| l.row == row).cloned().collect();
        key(grid, &item, &links, &found, block)
    });
    rows.collect()
}

fn changed(before: &[u64], after: &[u64]) -> Vec<usize> {
    (0..ROWS)
        .filter(|row| before[*row] != after[*row])
        .collect()
}

struct Case {
    seed: u64,
    text: String,
    row: usize,
    col: usize,
    plain: Vec<u64>,
}

fn for_each_case(check: impl Fn(&Case)) {
    let mut random = Random::from_clock();
    for _ in 0..200 {
        let text = random_text(&mut random);
        check(&Case {
            seed: random.seed,
            row: random.below(ROWS),
            col: random.below(COLS - 2),
            plain: keys(&showing(&text), &[], None),
            text,
        });
    }
}

#[test]
fn only_the_row_that_was_written_is_drawn_again() {
    for_each_case(|case| {
        let Case { text, plain, .. } = case;
        assert_eq!(keys(&showing(text), &[], None), *plain, "{}", case.seed);
        let at = format!("\x1b[{};{}H\x1b[0m", case.row + 1, case.col + 1);
        for piece in [
            "#",
            "\x1b[4mx",
            "\x1b[38;2;1;2;3mx",
            "\x1b[45mx",
            "x\u{302}",
        ] {
            let other = keys(&showing(&format!("{text}{at}{piece}")), &[], None);
            let found = changed(plain, &other);
            assert_eq!(found, [case.row], "seed {} {piece:?}", case.seed);
        }
    });
}

#[test]
fn a_link_or_a_cursor_draws_only_its_row_again() {
    for_each_case(|case| {
        let link = LinkSpan {
            row: case.row as isize,
            start: case.col,
            end: case.col + 1,
            target: String::new(),
            kind: LinkKind::Web,
        };
        let linked = keys(&showing(&case.text), &[link], None);
        assert_eq!(changed(&case.plain, &linked), [case.row], "{}", case.seed);

        let under = |col| {
            let place = CursorPlace {
                row: case.row,
                col,
                columns: 1,
                shape: CursorShape::default(),
            };
            keys(&showing(&case.text), &[], Some(place))
        };
        let (here, beside) = (under(case.col), under(case.col + 1));
        assert_eq!(changed(&case.plain, &here), [case.row], "{}", case.seed);
        assert_eq!(changed(&here, &beside), [case.row], "{}", case.seed);
    });
}

#[test]
fn a_selection_draws_only_its_row_again() {
    for_each_case(|case| {
        let mut selected = showing(&case.text);
        let screen = selected.screen_mut();
        screen.start_selection(SelectionKind::Simple, case.row, case.col);
        screen.extend_selection(case.row, case.col + 2);
        let line = screen.grid().view_row(case.row as isize);
        let held = line.expect("a row").len();
        let wanted: &[usize] = if case.col < held { &[case.row] } else { &[] };
        let selected = keys(&selected, &[], None);
        assert_eq!(changed(&case.plain, &selected), wanted, "{}", case.seed);
    });
}

#[test]
fn a_found_word_draws_its_rows_again_and_a_step_only_the_two_it_touches() {
    let text = "one\r\ntwo\r\none\r\ntwo\r\none";
    let plain = keys(&showing(text), &[], None);
    let mut searched = showing(text);
    searched.screen_mut().search("one");
    let found = keys(&searched, &[], None);
    assert_eq!(changed(&plain, &found), [0, 2, 4]);
    searched.screen_mut().step_search(Step::Older);
    let stepped = keys(&searched, &[], None);
    assert_eq!(changed(&found, &stepped), [2, 4]);
    searched.screen_mut().stop_search();
    assert_eq!(keys(&searched, &[], None), plain);
}
