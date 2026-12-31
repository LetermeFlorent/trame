use crate::feed;

const BLOCKED: &str = "\x1b]7501;state=blocked:kind=question:app=claude\x1b\\";
const WORKING: &str = "\x1b]7501;state=working:app=claude\x1b\\";
const IDLE: &str = "\x1b]7501;state=idle:app=claude\x1b\\";
const COMMAND: &str = "\x1b]133;C\x07";
const PROMPT: &str = "\x1b]133;A\x07";

#[test]
fn a_blocked_program_asks_until_it_works_again() {
    assert!(!feed(1, 10, "").screen().program_asking());
    for (input, asks) in [
        (BLOCKED.to_owned(), true),
        (format!("{BLOCKED}{WORKING}"), false),
        (format!("{BLOCKED}{IDLE}"), false),
        (format!("{BLOCKED}{PROMPT}"), false),
        (format!("{WORKING}{BLOCKED}"), true),
    ] {
        let terminal = feed(1, 10, &input);
        assert_eq!(terminal.screen().program_asking(), asks, "{input:?}");
    }
}

#[test]
fn a_question_stays_while_its_program_runs_and_leaves_with_it() {
    let mut terminal = feed(1, 10, &format!("{COMMAND}{WORKING}"));
    let question = Some("Which one?".to_owned());
    terminal.screen_mut().ask(question.clone());
    for step in [IDLE, WORKING, "text\r\n"] {
        terminal.feed(step.as_bytes());
        assert!(terminal.screen().program_asking(), "{step:?}");
        assert_eq!(terminal.screen().question(), question.as_deref());
    }
    terminal.feed(PROMPT.as_bytes());
    assert!(!terminal.screen().program_asking());
    assert_eq!(terminal.screen().question(), None);
}

#[test]
fn an_answered_question_is_gone() {
    let mut terminal = feed(1, 10, COMMAND);
    terminal.screen_mut().ask(Some("Sure?".to_owned()));
    terminal.screen_mut().ask(None);
    assert!(!terminal.screen().program_asking());
}
