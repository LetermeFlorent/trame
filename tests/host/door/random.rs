use trame::host::door::command::asked;
use trame::host::door::{Call, TabChange, heard};
use trame::theme::{Emblem, Swatch};

use crate::random::Random;

const ROUNDS: usize = 600;
const MAX_NAME: usize = 60;
const MAX_QUESTION: usize = 200;
const LETTERS: &str = "aZ9 =-_\"'\n\r\t\u{0}\u{1b}é漢\u{1f980}\u{202e}#:/\\";

struct Order {
    name: String,
    color: Option<Swatch>,
    fill: Option<bool>,
    icon: Option<Emblem>,
    question: String,
}

fn words_of(random: &mut Random, longest: usize) -> String {
    let letters: Vec<char> = LETTERS.chars().collect();
    let length = random.below(longest);
    let letter = |_| letters[random.below(letters.len())];
    (0..length).map(letter).collect()
}

fn any_order(random: &mut Random) -> Order {
    Order {
        name: words_of(random, 90),
        color: match random.below(3) {
            0 => None,
            1 => Some(Swatch::ALL[random.below(Swatch::ALL.len())]),
            _ => Some(Swatch::custom(random.below(1 << 24) as u32)),
        },
        fill: [None, Some(true), Some(false)][random.below(3)],
        icon: match random.below(4) {
            0 => None,
            1 => Some(Emblem::ALL[random.below(Emblem::ALL.len())]),
            2 => Emblem::parse("letters:\u{1f3ae}"),
            _ => Emblem::parse("letters:AB"),
        },
        question: words_of(random, 260),
    }
}

fn typed(order: &Order) -> Vec<String> {
    let color = order.color.map_or("none".to_owned(), String::from);
    let icon = order.icon.map_or("none".to_owned(), String::from);
    let mut words = vec![
        "--name".to_owned(),
        order.name.clone(),
        format!("--color={color}"),
        format!("--icon={icon}"),
        "--ask".to_owned(),
        order.question.clone(),
    ];
    if let Some(fill) = order.fill {
        let value = if fill { "ON" } else { "off" };
        words.extend(["--fill".to_owned(), value.to_owned()]);
    }
    words
}

fn assert_clean(shown: &str, limit: usize, typed: &str) {
    assert!(shown.chars().count() <= limit, "{typed:?}");
    assert!(!shown.chars().any(char::is_control), "{typed:?}");
}

fn assert_kept(sent: &TabChange, order: &Order) {
    assert_clean(sent.name.as_deref().expect("a name"), MAX_NAME, &order.name);
    let question = sent.ask.clone().expect("a question or its end");
    let question = question.unwrap_or_default();
    assert_clean(&question, MAX_QUESTION, &order.question);
    assert_eq!(sent.color, Some(order.color));
    assert_eq!(sent.fill, order.fill);
    assert_eq!(sent.icon, Some(order.icon));
}

#[test]
fn any_change_arrives_as_it_was_sent() {
    let mut random = Random::from_clock();
    let seed = random.seed;
    for _ in 0..ROUNDS {
        let order = any_order(&mut random);
        let sent = asked(&typed(&order), Some("1a-2b-0".to_owned())).expect("a valid order");
        assert_kept(&sent, &order);
        let heard = heard(sent.message().as_bytes());
        assert_eq!(heard, Some(Call::Tab(sent)), "seed {seed}");
    }
}
