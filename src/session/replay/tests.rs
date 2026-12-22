use std::path::PathBuf;

use super::{leading_size, restored};
use crate::session::journal::Journal;
use crate::session::pty::ShellCommand;
use crate::session::transcript::size_mark;
use crate::session::{MAX_TRANSCRIPT_BYTES, SessionOptions, TranscriptCopy};
use crate::term::grid::Row;
use crate::term::{Cell, ReportedColors, Terminal};

const CASES: u64 = 600;
const HISTORY: usize = 60;

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % limit
    }
}

struct Live {
    terminal: Terminal,
    journal: Journal,
    saved: Vec<u8>,
}

impl Live {
    fn new(rows: usize, cols: usize) -> Self {
        Self {
            terminal: Terminal::new(rows, cols, HISTORY),
            journal: Journal::create().expect("a journal"),
            saved: Vec::new(),
        }
    }

    fn hear(&mut self, bytes: &[u8]) {
        let end = self.journal.record(bytes).expect("recorded");
        self.terminal.feed(bytes);
        self.journal.set_fed(end);
    }

    fn save(&mut self) {
        let copy = TranscriptCopy::of(&self.terminal);
        self.saved = copy.encode(MAX_TRANSCRIPT_BYTES);
        let mark = self.journal.fed() - self.terminal.unfinished_bytes() as u64;
        self.journal.settle(mark, copy.prelude());
    }

    fn resize(&mut self, rows: usize, cols: usize) {
        self.terminal.screen_mut().resize(rows, cols);
        self.journal.record(&size_mark(rows, cols));
    }

    fn after_crash(&self) -> Terminal {
        let screen = self.terminal.screen();
        joined(
            &self.saved,
            &self.journal.content(),
            (screen.rows(), screen.cols()),
        )
    }
}

fn joined(transcript: &[u8], backlog: &[u8], size: (usize, usize)) -> Terminal {
    let shell = ShellCommand {
        program: PathBuf::from("/bin/sh"),
        args: Vec::new(),
        env: Vec::new(),
    };
    let options = SessionOptions {
        shell: &shell,
        cwd: None,
        rows: size.0,
        cols: size.1,
        history: HISTORY,
        colors: ReportedColors::default(),
        transcript,
    };
    restored(&options, backlog, size)
}

fn shown_row(row: &Row) -> String {
    let style = |cell: &Cell| (cell.fg, cell.bg, cell.flags);
    let cells = row.cells();
    let width = cells.iter().rposition(|cell| !cell.is_blank());
    let cells = &cells[..width.map_or(0, |last| last + 1)];
    let text: String = cells.iter().map(|cell| cell.ch).collect();
    let styles: Vec<_> = cells
        .chunk_by(|one, two| style(one) == style(two))
        .map(|run| (run.len(), run[0].fg, run[0].bg, run[0].flags))
        .collect();
    let marks: String = (0..cells.len())
        .flat_map(|col| row.marks(col).chars().collect::<Vec<_>>())
        .collect();
    format!("{text:?} {marks:?} {styles:?}")
}

fn state(terminal: &Terminal) -> String {
    let screen = terminal.screen();
    let cursor = (
        screen.cursor.row,
        screen.cursor.col,
        screen.cursor.pending_wrap,
    );
    let pen = (
        screen.cursor.template.fg,
        screen.cursor.template.bg,
        screen.cursor.template.flags,
    );
    let grid = &screen.primary;
    let mut lines: Vec<String> = (grid.first_line()..grid.end_line())
        .filter_map(|line| grid.line(line))
        .map(shown_row)
        .collect();
    if (0..screen.rows()).all(|row| grid.row(row).is_blank())
        && lines.iter().all(|line| line.starts_with("\"\""))
    {
        lines.clear();
    }
    format!(
        "{cursor:?} {pen:?} {:?} {:?} {:?} {:?} {:?}\n{}",
        screen.modes,
        screen.charsets,
        (screen.scroll_top, screen.scroll_bottom),
        screen.title,
        screen.cursor_shape,
        lines.join("\n"),
    )
}

fn piece(random: &mut Random, count: &mut usize) -> Vec<u8> {
    let number = random.below(9) + 1;
    let other = random.below(24) + 1;
    *count += 1;
    match random.below(30) {
        0..=9 => format!("line {count}\r\n"),
        10 => format!("\x1b[3{}mcolour {count}\x1b[0m\r\n", number % 8),
        11 => "a long line that wraps around the edge more than once, ".repeat(number % 3 + 1),
        12 => format!("\x1b[{number}A"),
        13 => format!("\x1b[{number};{other}H"),
        14 => "\x1b[2K".into(),
        15 => "\x1b[J".into(),
        16 => "\x1b[2J\x1b[H".into(),
        17 => "\u{4E2D}\u{6587}e\u{301}\u{1F600}".into(),
        18 => "\x1b[?1049h".into(),
        19 => "\x1b[?1049l".into(),
        20 => format!("\x1b[{};{}r", number % 3 + 1, number % 3 + 3),
        21 => "\x1b[r".into(),
        22 => format!("\x1b[1;4;48;5;{other}m"),
        23 => "\x1b7".into(),
        24 => "\x1b8".into(),
        25 => format!("\x1b]0;title {count}\x07"),
        26 => [
            "\x1b[?25l",
            "\x1b[?25h",
            "\x1b[?2004h",
            "\x1b[?1000h",
            "\x1b[?7l",
            "\x1b[?7h",
        ][number % 6]
            .into(),
        27 => format!("\x1b[{}L\x1b[{}M", number % 3 + 1, number % 2 + 1),
        28 => ["\x1b(0lqk", "\x1b(B", "\x1b[4h", "\x1b[4l", "\x1b[5 q"][number % 5].into(),
        _ => format!("\r\n\r\n\x1b[{number}Cx"),
    }
    .into_bytes()
}

#[test]
fn a_crash_at_any_moment_loses_nothing() {
    for seed in 1..=CASES {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut live = Live::new(random.below(12) + 5, random.below(40) + 10);
        let mut count = 0;
        let mut waiting = Vec::new();
        for _ in 0..random.below(200) {
            waiting.extend(piece(&mut random, &mut count));
            let cut = random.below(waiting.len() + 1);
            let rest = waiting.split_off(cut);
            live.hear(&waiting);
            waiting = rest;
            if random.below(12) == 0 {
                live.save();
                assert_eq!(
                    state(&live.after_crash()),
                    state(&live.terminal),
                    "seed {seed}, saved"
                );
            }
        }
        assert_eq!(
            state(&live.after_crash()),
            state(&live.terminal),
            "seed {seed}"
        );
    }
}

#[test]
fn a_resize_between_two_saves_loses_no_line() {
    for seed in 1..=CASES {
        let mut random = Random(seed.wrapping_mul(0xD1B5_4A32_D192_ED03));
        let mut live = Live::new(10, 40);
        for number in 0..HISTORY / 2 {
            live.hear(format!("line {number}\r\n").as_bytes());
            match random.below(10) {
                0 => live.save(),
                1 => live.resize(random.below(20) + 4, random.below(40) + 20),
                _ => {}
            }
        }
        assert_eq!(
            state(&live.after_crash()),
            state(&live.terminal),
            "seed {seed}"
        );
    }
}

#[test]
fn nothing_saved_and_nothing_heard_is_an_empty_terminal() {
    let live = Live::new(5, 20);
    assert_eq!(state(&live.after_crash()), state(&live.terminal));
    let mut saved = Live::new(5, 20);
    saved.save();
    assert_eq!(state(&saved.after_crash()), state(&saved.terminal));
}

#[test]
fn old_clipboard_writes_questions_and_alerts_are_not_played_again() {
    let mut live = Live::new(5, 20);
    live.hear(b"\x1b]52;c;c2VjcmV0\x07\x1b[c\x1b[6n\x1b]9;done\x07ok");
    assert!(!live.terminal.screen().responses.is_empty());
    let after = live.after_crash();
    let screen = after.screen();
    assert!(screen.responses.is_empty());
    assert_eq!((&screen.clipboard, &screen.attention), (&None, &None));
    assert!(!screen.replaying);
}

#[test]
fn a_program_cannot_resize_the_live_terminal() {
    let mut terminal = Terminal::new(5, 20, HISTORY);
    terminal.feed(&size_mark(50, 90));
    assert_eq!(
        (terminal.screen().rows(), terminal.screen().cols()),
        (5, 20)
    );
}

#[test]
fn only_a_whole_size_mark_is_read() {
    assert_eq!(leading_size(&size_mark(24, 80)), Some((24, 80)));
    let wrong = [
        "",
        "\x1b[?",
        "\x1b[?7501;24;80",
        "\x1b[?7501;24t",
        "\x1b[?7501;0;80t",
        "\x1b[?7501;24;80;1t",
        "\x1b[?7502;24;80t",
        "\x1b[?7501;24;9999t",
        "\x1b[?7501;24;99999t",
        "x\x1b[?7501;24;80t",
    ];
    for text in wrong {
        assert_eq!(leading_size(text.as_bytes()), None, "{text:?}");
    }
}
