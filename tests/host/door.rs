use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use trame::host::door::command::asked;
use trame::host::door::{Call, OPEN, TabChange, heard, knock, listen, tell};
use trame::theme::Swatch;

use crate::scratch::Scratch;

const PATIENCE: Duration = Duration::from_secs(5);

#[test]
fn the_open_message_is_heard_with_its_folder() {
    assert_eq!(heard(OPEN), Some(Call::Open(None)));
    let folder = Some(PathBuf::from("C:/work"));
    assert_eq!(heard(&b"open\nC:/work"[..]), Some(Call::Open(folder)));
    assert_eq!(heard(&b"close\n"[..]), None);
    assert_eq!(heard(&b"open"[..]), None);
    assert_eq!(heard(&b""[..]), None);
}

#[test]
fn nobody_answers_a_door_nobody_listens_at() {
    let scratch = Scratch::new("door-closed");
    assert!(!knock(scratch.path(), None));
}

#[test]
fn a_knock_reaches_the_listener_every_time() {
    let scratch = Scratch::new("door-open");
    let (sender, receiver) = mpsc::channel();
    listen(scratch.path(), move |call| {
        sender.send(call).expect("test receiver")
    });
    let work = Path::new("C:/work");
    for opened in [None, Some(work)] {
        assert!(knock(scratch.path(), opened));
        let heard = receiver
            .recv_timeout(PATIENCE)
            .expect("the listener heard the knock");
        assert_eq!(heard, Call::Open(opened.map(Path::to_path_buf)));
    }
    let change = change("1a-2b-0", Some("tests"), Some(Some(Swatch::Green)));
    tell(scratch.path(), &change).expect("the door answers");
    let heard = receiver
        .recv_timeout(PATIENCE)
        .expect("the change is heard");
    assert_eq!(heard, Call::Tab(change));
}

fn change(tab: &str, name: Option<&str>, color: Option<Option<Swatch>>) -> TabChange {
    TabChange {
        tab: tab.to_owned(),
        name: name.map(str::to_owned),
        color,
        fill: None,
    }
}

#[test]
fn a_broken_tab_message_changes_nothing() {
    for message in [
        "tab\n",
        "tab\n1a\n",
        "tab\n\nname x\n",
        "tab\n../1a\nname x\n",
        "tab\n1a\nname\n",
        "tab\n1a\ncolor mauve\n",
        "tab\n1a\nname x\ncolor mauve\n",
        "tab\n1a\nclose now\n",
        "tab\n1a\nfill maybe\n",
        "tab\n1a\nfill\n",
        "tab 1a\nname x\n",
    ] {
        assert_eq!(heard(message.as_bytes()), None, "{message:?}");
    }
    assert_eq!(heard(&b"tab\n1a\nname \xff\n"[..]), None);
}

#[test]
fn a_hostile_name_is_cleaned_on_arrival() {
    let named = |name: &str| match heard(format!("tab\n1a\nname {name}\n").as_bytes()) {
        Some(Call::Tab(change)) => change.name,
        other => panic!("{other:?}"),
    };
    assert_eq!(named("a\x1b]0;b\x07c\td"), Some("a ]0;b c d".to_owned()));
    assert_eq!(named("\u{202e}abc\u{2066}"), Some("abc".to_owned()));
    assert_eq!(named("   "), Some(String::new()));
    let long = named(&"é".repeat(20_000)).expect("a name");
    assert_eq!(long.chars().count(), 60);
}

#[test]
fn any_change_arrives_as_it_was_sent() {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |elapsed| elapsed.as_nanos() as u64 | 1);
    println!("seed {seed}");
    let mut state = seed;
    let mut next = |limit: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % limit
    };
    let letters: Vec<char> = "aZ9 =-_\"'\n\r\t\u{0}\u{1b}é漢🦀\u{202e}#:/\\"
        .chars()
        .collect();
    for _ in 0..600 {
        let name: String = (0..next(90))
            .map(|_| letters[next(letters.len() as u64) as usize])
            .collect();
        let color = match next(3) {
            0 => None,
            1 => Some(Swatch::ALL[next(8) as usize]),
            _ => Some(Swatch::custom(next(1 << 24) as u32)),
        };
        let fill = [None, Some(true), Some(false)][next(3) as usize];
        let mut words = vec![
            "--name".to_owned(),
            name.clone(),
            format!("--color={}", color.map_or("none".to_owned(), String::from)),
        ];
        if let Some(fill) = fill {
            words.extend(["--fill".to_owned(), if fill { "ON" } else { "off" }.to_owned()]);
        }
        let sent = asked(&words, Some("1a-2b-0".to_owned())).expect("a valid order");
        let shown = sent.name.clone().expect("a name");
        assert!(shown.chars().count() <= 60, "{name:?}");
        assert!(!shown.chars().any(char::is_control), "{name:?}");
        assert_eq!(sent.color, Some(color));
        assert_eq!(sent.fill, fill);
        assert_eq!(heard(sent.message().as_bytes()), Some(Call::Tab(sent)));
    }
}

#[test]
fn a_wrong_order_says_why() {
    let ask = |words: &[&str], tab: Option<&str>| {
        let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        asked(&words, tab.map(str::to_owned))
    };
    let refused = |words: &[&str], reason: &str| {
        let problem = ask(words, Some("1a")).expect_err("refused");
        assert!(problem.contains(reason), "{problem}");
    };
    refused(&[], "nothing to change");
    refused(&["--name"], "--name needs a value");
    refused(&["--color", "mauve"], "mauve is not a color");
    refused(&["--colour", "red"], "--colour is not known");
    refused(&["hello"], "hello is not known");
    refused(&["--fill"], "--fill needs a value");
    refused(&["--fill", "yes"], "yes is not on or off");
    refused(&["--fill", ""], " is not on or off");
    let filled = ask(&["--fill=on"], Some("1a")).expect("fill alone is a change");
    assert_eq!(filled.fill, Some(true));
    let outside = ask(&["--name", "x"], None).expect_err("refused");
    assert!(outside.contains("does not run in a Trame tab"));
    let given = ask(&["--name", "", "--color", "RED"], Some("1a"));
    assert_eq!(given, Ok(change("1a", Some(""), Some(Some(Swatch::Red)))));
}
