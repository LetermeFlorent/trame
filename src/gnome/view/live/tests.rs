use std::sync::{Arc, Mutex};

use trame::session::SessionId;
use trame::term::Terminal;

use super::BoundSession;
use crate::gnome::actions::tests::with_gtk;
use crate::gnome::view::TermView;

#[test]
fn changed_only_after_new_output_or_scroll() {
    with_gtk(|| {
        let view = TermView::new();
        let terminal = Arc::new(Mutex::new(Terminal::new(4, 20, 10)));
        view.bind(BoundSession {
            id: SessionId(1),
            terminal: terminal.clone(),
            cwd: None,
            writer: Box::new(|_| {}),
            focus: Box::new(|| {}),
            resized: Box::new(|_, _| {}),
        });
        assert!(view.changed());
        assert!(!view.changed());
        terminal.lock().unwrap().feed(b"text");
        assert!(view.changed());
        assert!(!view.changed());
        view.set_scroll(0.5);
        assert!(view.changed());
        assert!(!view.changed());
    });
}
