use crate::term::{MAX_REPLAYED_SIDE, REPLAYED_SIZE, Terminal};

use super::SessionOptions;

const LINE_END: &[u8] = b"\r\n";
const MARK_START: &[u8] = b"\x1b[?";
const MARK_END: u8 = b't';
const MAX_MARK: usize = 32;

pub(super) fn restored(
    options: &SessionOptions,
    backlog: &[u8],
    (rows, cols): (usize, usize),
) -> Terminal {
    let saved = leading_size(backlog);
    let (first_rows, first_cols) = saved.unwrap_or((rows, cols));
    let mut terminal = Terminal::new(first_rows, first_cols, options.history);
    terminal.screen_mut().set_reported_colors(options.colors);
    let text = options.transcript;
    terminal.feed(match saved {
        Some(_) => text.strip_suffix(LINE_END).unwrap_or(text),
        None => text,
    });
    if !backlog.is_empty() {
        terminal.replay(backlog);
        terminal.screen_mut().resize(rows, cols);
    }
    terminal
}

fn leading_size(backlog: &[u8]) -> Option<(usize, usize)> {
    let rest = backlog.strip_prefix(MARK_START)?;
    let end = rest
        .iter()
        .take(MAX_MARK)
        .position(|byte| *byte == MARK_END)?;
    let mut numbers = std::str::from_utf8(&rest[..end])
        .ok()?
        .split(';')
        .map(|number| number.parse::<u16>().ok());
    if numbers.next()?? != REPLAYED_SIZE {
        return None;
    }
    let side = |number: u16| {
        let side = usize::from(number);
        (1..=MAX_REPLAYED_SIDE).contains(&side).then_some(side)
    };
    let (rows, cols) = (side(numbers.next()??)?, side(numbers.next()??)?);
    numbers.next().is_none().then_some((rows, cols))
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
