use std::fmt::Write;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::glib;

use super::Preview;
use crate::gnome::actions::tests::with_gtk;

const FRAME: Duration = Duration::from_millis(250);

fn shown(preview: &Preview) -> String {
    let buffer = preview.view.buffer();
    let (start, end) = buffer.bounds();
    buffer.text(&start, &end, true).to_string()
}

fn wait_for(preview: &Preview, last: &str) -> Duration {
    let context = glib::MainContext::default();
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut longest = Duration::ZERO;
    while !shown_end(preview, last) {
        assert!(Instant::now() < deadline, "{last} never showed");
        let turn = Instant::now();
        if !context.iteration(false) {
            std::thread::sleep(Duration::from_millis(1));
        }
        longest = longest.max(turn.elapsed());
    }
    longest
}

fn shown_end(preview: &Preview, last: &str) -> bool {
    let buffer = preview.view.buffer();
    let end = buffer.end_iter();
    let mut start = end;
    start.backward_chars(last.chars().count() as i32);
    buffer.text(&start, &end, true) == last
}

#[test]
fn a_huge_document_shows_whole_without_freezing() {
    with_gtk(|| {
        let mut text = String::new();
        for number in 0..40_000 {
            let _ = writeln!(
                text,
                "## Part {number}\n\nSome **bold** é and [a link](https://a.org/{number}) with `code`.\n"
            );
        }
        text.push_str("The very end");
        assert!(text.len() > 3 << 20);
        let source = gtk::TextBuffer::new(None);
        source.set_text(&text);
        let preview = Preview::new();
        preview.render(&source);
        let longest = wait_for(&preview, "The very end");
        assert!(longest < FRAME, "one step took {longest:?}");
        assert_eq!(preview.links.borrow().len(), 40_000);
        let whole = shown(&preview);
        for number in [0, 1, 777, 39_999] {
            let line = format!("Part {number}\n\nSome bold é and ");
            let at = whole.find(&line).expect("the part") + line.len();
            let offset = whole[..at].chars().count() as i32;
            let url = Some(format!("https://a.org/{number}"));
            assert_eq!(preview.link_over(offset), url);
            assert_eq!(preview.link_over(offset + 5), url);
            assert_eq!(preview.link_over(offset - 1), None);
            assert_eq!(preview.link_over(offset + 6), None);
        }
    });
}

#[test]
fn only_the_last_asked_text_is_shown() {
    with_gtk(|| {
        let source = gtk::TextBuffer::new(None);
        let preview = Preview::new();
        source.set_text(&"old *text*\n\n".repeat(20_000));
        preview.render(&source);
        source.set_text("# New");
        preview.render(&source);
        assert_eq!(shown(&preview), "");
        preview.stale.set(true);
        preview.render(&source);
        wait_for(&preview, "New");
        let quiet = Instant::now() + Duration::from_millis(300);
        while Instant::now() < quiet {
            glib::MainContext::default().iteration(false);
        }
        assert_eq!(shown(&preview), "New");
        source.set_text("");
        preview.stale.set(true);
        preview.render(&source);
        assert_eq!(shown(&preview), "");
    });
}
