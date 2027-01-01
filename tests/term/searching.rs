use trame::term::grid::{Grid, GridPoint};
use trame::term::{Found, Step, Tally, Terminal};

use crate::random::Random;

const RUNS: usize = 300;
const STEPS: usize = 60;

fn searched(rows: usize, cols: usize, text: &str, wanted: &str) -> Terminal {
    let mut terminal = Terminal::new(rows, cols, 100);
    terminal.feed(text.as_bytes());
    terminal.screen_mut().search(wanted);
    terminal
}

fn all(terminal: &Terminal) -> Vec<(Found, bool)> {
    let grid = terminal.screen().grid();
    terminal
        .screen()
        .found_in(grid.first_line()..=grid.end_line())
}

fn places(terminal: &Terminal) -> Vec<(u64, usize, usize)> {
    let spans = all(terminal).into_iter().map(|(found, _)| found);
    spans
        .map(|found| (found.start.line, found.start.col, found.end.col))
        .collect()
}

fn tally(terminal: &Terminal) -> (usize, usize) {
    let Tally { rank, total } = terminal.screen().search_tally().expect("a search");
    (rank, total)
}

fn current(terminal: &Terminal) -> Option<GridPoint> {
    let found = all(terminal).into_iter().find(|(_, current)| *current);
    found.map(|(found, _)| found.start)
}

fn lines(count: usize) -> String {
    (0..count).map(|line| format!("line {line}\r\n")).collect()
}

#[test]
fn capitals_and_accents_do_not_matter_either_way() {
    let text = "\u{c9}t\u{e9} ete E\u{301}TE\u{301} l\u{2019}eau";
    for wanted in ["ete", "\u{c9}T\u{c9}", "e\u{301}te\u{301}"] {
        let terminal = searched(3, 40, text, wanted);
        assert_eq!(places(&terminal), [(0, 0, 2), (0, 4, 6), (0, 8, 10)]);
    }
    assert_eq!(places(&searched(3, 40, text, "l'eau")), [(0, 12, 16)]);
}

#[test]
fn a_word_cut_by_the_edge_of_the_window_is_found_whole() {
    let terminal = searched(4, 5, "abcdefgh", "defg");
    let (found, _) = all(&terminal)[0];
    assert_eq!(found.start, GridPoint::new(0, 3));
    assert_eq!(found.end, GridPoint::new(1, 1));
    assert!(all(&searched(4, 5, "abcd\r\nefgh", "de")).is_empty());
}

#[test]
fn a_space_at_the_edge_survives_in_the_history() {
    let text = format!("abcd efgh\r\n{}", lines(10));
    let terminal = searched(3, 5, &text, "abcd efgh");
    assert_eq!(all(&terminal).len(), 1);
    assert!(all(&searched(3, 5, &text, "abcdefgh")).is_empty());
}

#[test]
fn wide_letters_are_covered_over_their_two_columns() {
    let terminal = searched(3, 20, "a\u{4f60}\u{597d}b", "\u{597d}");
    assert_eq!(places(&terminal), [(0, 3, 4)]);
}

#[test]
fn nothing_typed_or_nothing_there_finds_nothing() {
    for wanted in ["", "   ", "\u{301}", "absent"] {
        let terminal = searched(3, 20, "some text", wanted);
        assert_eq!((all(&terminal).len(), tally(&terminal)), (0, (0, 0)));
    }
    let mut terminal = searched(3, 20, "", "a");
    terminal.screen_mut().step_search(Step::Older);
    assert_eq!(tally(&terminal), (0, 0));
}

#[test]
fn hidden_text_stays_hidden() {
    assert!(all(&searched(3, 20, "\x1b[8msecret\x1b[0m", "secret")).is_empty());
}

#[test]
fn the_newest_comes_first_then_each_step_goes_up_and_around() {
    let mut terminal = searched(4, 20, &lines(30), "line 1");
    assert_eq!(tally(&terminal), (1, 11));
    assert_eq!(current(&terminal), Some(GridPoint::new(19, 0)));
    terminal.screen_mut().step_search(Step::Older);
    assert_eq!(tally(&terminal), (2, 11));
    terminal.screen_mut().step_search(Step::Newer);
    terminal.screen_mut().step_search(Step::Newer);
    assert_eq!(tally(&terminal), (11, 11));
    assert_eq!(current(&terminal), Some(GridPoint::new(1, 0)));
    terminal.screen_mut().step_search(Step::Older);
    assert_eq!(tally(&terminal), (1, 11));
}

#[test]
fn the_result_is_brought_into_view_and_new_text_does_not_move_it() {
    let mut terminal = searched(6, 20, &lines(50), "line 7");
    let visible = |terminal: &Terminal| {
        let grid = terminal.screen().grid();
        let first = grid.first_visible_line();
        (first..first + grid.rows() as u64).contains(&7)
    };
    assert!(visible(&terminal));
    terminal.feed(lines(3).as_bytes());
    terminal.screen_mut().search("line 7");
    assert!(visible(&terminal));
    assert_eq!(current(&terminal), Some(GridPoint::new(7, 0)));
}

#[test]
fn typing_more_letters_keeps_looking_from_the_same_place() {
    let mut terminal = searched(4, 20, "alpha\r\nalp\r\nal\r\n", "a");
    assert_eq!(current(&terminal), Some(GridPoint::new(2, 0)));
    for (wanted, line) in [("al", 2), ("alp", 1), ("alph", 0), ("al", 2)] {
        terminal.screen_mut().search(wanted);
        assert_eq!(current(&terminal), Some(GridPoint::new(line, 0)));
    }
}

#[test]
fn a_full_screen_program_is_searched_alone_and_the_text_comes_back_after() {
    let mut terminal = searched(4, 20, "word\r\n", "word");
    terminal.feed(b"\x1b[?1049h\x1b[Hword word");
    terminal.screen_mut().search("word");
    assert_eq!(tally(&terminal).1, 2);
    terminal.feed(b"\x1b[?1049l");
    terminal.screen_mut().search("word");
    assert_eq!(tally(&terminal).1, 1);
}

#[test]
fn a_cleared_or_reset_screen_forgets_its_results_but_keeps_searching() {
    for clear in ["\x1b[H\x1b[2J\x1b[3J", "\x1bc"] {
        let mut terminal = searched(4, 20, &lines(20), "line");
        terminal.feed(clear.as_bytes());
        terminal.screen_mut().search("line");
        assert_eq!(tally(&terminal), (0, 0));
        terminal.feed(b"line");
        terminal.screen_mut().search("line");
        assert_eq!(tally(&terminal), (1, 1));
        terminal.screen_mut().stop_search();
        assert_eq!(terminal.screen().search_tally(), None);
    }
}

fn written(grid: &Grid) -> Vec<(char, GridPoint)> {
    let mut text = Vec::new();
    for line in grid.first_line()..grid.end_line() {
        let row = grid.line(line).expect("a kept line");
        for (col, cell) in row.cells().iter().take(grid.cols()).enumerate() {
            text.push((cell.ch.to_ascii_lowercase(), GridPoint::new(line, col)));
        }
        if !row.wrapped {
            text.push(('\n', GridPoint::new(line, grid.cols())));
        }
    }
    text
}

fn check(terminal: &Terminal, wanted: &str, seed: u64) {
    let wanted: Vec<char> = wanted.chars().collect();
    let text = written(terminal.screen().grid());
    let found: Vec<Found> = all(terminal).into_iter().map(|(found, _)| found).collect();
    assert!(
        found.windows(2).all(|two| two[0].end < two[1].start),
        "{seed}"
    );
    let repeats =
        wanted.len() > 1 && wanted.first() == wanted.last() || wanted == ['a', 'b', 'a', 'b'];
    let real: Vec<(GridPoint, GridPoint)> = text
        .windows(wanted.len())
        .filter(|letters| letters.iter().map(|(ch, _)| ch).eq(&wanted))
        .map(|letters| (letters[0].1, letters[wanted.len() - 1].1))
        .collect();
    for one in &found {
        assert!(real.contains(&(one.start, one.end)), "{seed}: {one:?}");
    }
    for (start, end) in real {
        let covered = found.iter().any(|one| one.start <= end && start <= one.end);
        let beheaded = repeats && start.line == terminal.screen().grid().first_line();
        assert!(covered || beheaded, "{seed}: {start:?} missed");
    }
    let (rank, total) = tally(terminal);
    assert_eq!(total, found.len(), "{seed}");
    assert_eq!(rank == 0, found.is_empty(), "{seed}");
    assert_eq!(current(terminal).is_some(), !found.is_empty(), "{seed}");
}

#[test]
fn following_the_output_finds_exactly_what_a_fresh_look_would() {
    let mut random = Random::from_clock();
    for _ in 0..RUNS {
        let (rows, cols) = (1 + random.below(6), 1 + random.below(9));
        let mut terminal = Terminal::new(rows, cols, random.below(12));
        let wanted = ["a", "ab", "aa", "aab", "ba a", "abab"][random.below(6)];
        for _ in 0..STEPS {
            match random.below(13) {
                12 => terminal.feed(b"\x1bc"),
                0 => terminal
                    .screen_mut()
                    .resize(1 + random.below(6), 1 + random.below(9)),
                1 => terminal.feed(b"\x1b[H\x1b[2J"),
                2 => terminal.feed(b"\x1b[3J"),
                3 => terminal.feed([&b"\x1b[?1049h"[..], b"\x1b[?1049l"][random.below(2)]),
                4 => terminal.feed(format!("\x1b[{}A\x1b[K", random.below(4)).as_bytes()),
                5 => terminal.screen_mut().set_history(random.below(12)),
                6 => terminal
                    .screen_mut()
                    .step_search([Step::Older, Step::Newer][random.below(2)]),
                _ => {
                    let letter = |random: &mut Random| b"aAbB \n"[random.below(6)];
                    let text: Vec<u8> =
                        (0..random.below(30)).map(|_| letter(&mut random)).collect();
                    terminal.feed(
                        String::from_utf8_lossy(&text)
                            .replace('\n', "\r\n")
                            .as_bytes(),
                    );
                }
            }
            if random.below(3) > 0 {
                terminal.screen_mut().search(wanted);
                check(&terminal, wanted, random.seed);
            }
        }
    }
}
