use trame::host::door::command::asked;
use trame::host::door::{Call, TabChange, heard};

use crate::random::Random;

const ROUNDS: usize = 800;
const LONGEST: usize = 1000;
const LETTERS: &str = "aZ9 =-_\"'$;|&\\é漢\u{1f980}";
const CONTROLS: &str = "\n\r\t\u{0}\u{1b}\u{7f}\u{85}";

fn ask(line: &str) -> Result<TabChange, String> {
    let words = ["--rerun".to_owned(), line.to_owned()];
    asked(&words, Some("1a-2b-0".to_owned()))
}

fn arrived(change: &TabChange) -> Option<TabChange> {
    match heard(change.message().as_bytes()) {
        Some(Call::Tab(change)) => Some(change),
        _ => None,
    }
}

#[test]
fn a_command_to_type_again_is_taken_whole_or_refused() {
    for good in ["clm --reopen .claude 0a1b-2c", "a", &"é".repeat(LONGEST)] {
        let sent = ask(good).expect("a command");
        assert_eq!(sent.rerun, Some(Some(good.to_owned())));
        assert_eq!(arrived(&sent), Some(sent));
    }
    let forgotten = ask("").expect("nothing to type again");
    assert_eq!(forgotten.rerun, Some(None));
    assert_eq!(arrived(&forgotten), Some(forgotten));
    let long = "x".repeat(LONGEST + 1);
    for bad in ["   ", "ls\nrm x", "ls\r", "\tls", "a\u{1b}[2J", &long] {
        let problem = ask(bad).expect_err("refused");
        assert!(problem.contains("is not a command of one line"), "{bad:?}");
    }
    let alone = asked(&["--rerun".to_owned()], Some("1a".to_owned()));
    assert!(
        alone
            .expect_err("refused")
            .contains("--rerun needs a value")
    );
}

#[test]
fn a_broken_command_changes_nothing_on_arrival() {
    let long = "x".repeat(LONGEST + 1);
    for bad in ["a\rb", "a\u{1b}b", "a\tb", "a\u{0}", "  ", &long] {
        let message = format!("tab\n1a\nname x\nrerun {bad}\n");
        assert_eq!(heard(message.as_bytes()), None, "{bad:?}");
    }
    assert_eq!(heard(&b"tab\n1a\nrerun\n"[..]), None);
    assert_eq!(heard(&b"tab\n1a\nrerun a\nb\n"[..]), None);
}

#[test]
fn any_command_arrives_as_it_was_typed_or_not_at_all() {
    let mut random = Random::from_clock();
    let letters: Vec<char> = LETTERS.chars().collect();
    let controls: Vec<char> = CONTROLS.chars().collect();
    for round in 0..ROUNDS {
        let context = format!("seed {} round {round}", random.seed);
        let longest = [12, 1100][random.below(2)];
        let length = random.below(longest);
        let mut line: Vec<char> = (0..length)
            .map(|_| letters[random.below(letters.len())])
            .collect();
        let spoiled = !line.is_empty() && random.below(3) == 0;
        if spoiled {
            let place = random.below(line.len());
            line[place] = controls[random.below(controls.len())];
        }
        let line: String = line.into_iter().collect();
        let wanted = match (line.is_empty(), line.trim().is_empty()) {
            (true, _) => Some(None),
            (_, true) => None,
            _ if spoiled || length > LONGEST => None,
            _ => Some(Some(line.trim().to_owned())),
        };
        let sent = ask(&line).ok();
        let typed = sent.as_ref().and_then(|sent| sent.rerun.clone());
        assert_eq!(typed, wanted, "{context} {line:?}");
        if let Some(sent) = sent {
            assert_eq!(arrived(&sent), Some(sent), "{context}");
        }
    }
}
