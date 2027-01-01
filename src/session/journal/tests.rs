use std::time::SystemTime;

#[cfg(unix)]
use super::platform::held_bytes;
use super::{CUT_SEARCH, HEAD_LEN, Head, Journal, KEPT_BYTES, MAGIC, SLACK, SLOT};

const STATE: &[u8] = b"<state>";
#[cfg(target_os = "linux")]
const MOST_HELD: u64 = KEPT_BYTES + SLACK + super::DATA;
#[cfg(all(unix, not(target_os = "linux")))]
const MOST_HELD: u64 = super::RING + super::DATA;

fn pair() -> (Journal, Journal) {
    let keeper = Journal::create().expect("a journal");
    let client = Journal::adopt(keeper.share().expect("shared")).expect("adopted");
    (keeper, client)
}

#[test]
fn what_one_side_writes_the_other_side_reads() {
    let (keeper, client) = pair();
    assert_eq!(keeper.content(), b"");
    assert_eq!(client.record(b"one "), Some(4));
    assert_eq!(keeper.record(b"two "), Some(8));
    assert_eq!(client.record(b"three"), Some(13));
    assert_eq!(keeper.content(), b"one two three");
    assert_eq!(client.content(), b"one two three");
    let late = Journal::adopt(keeper.share().expect("shared")).expect("adopted");
    assert_eq!(late.fed(), 13);
}

#[test]
fn saved_bytes_leave_and_the_state_takes_their_place() {
    let (keeper, client) = pair();
    client.record(b"saved|kept");
    client.settle(6, b"<state>");
    assert_eq!(keeper.content(), b"<state>kept");
    client.record(b"!");
    assert_eq!(keeper.content(), b"<state>kept!");
    client.settle(11, b"<next>");
    assert_eq!(keeper.content(), b"<next>");
    client.settle(3, b"<old>");
    client.settle(99, b"<wrong>");
    assert_eq!(keeper.content(), b"<next>");
    client.settle(11, &vec![b'x'; SLOT as usize + 1]);
    assert_eq!(keeper.content(), b"");
}

#[test]
fn a_silenced_journal_holds_nothing() {
    let (keeper, client) = pair();
    client.record(b"private");
    client.set_recording(false);
    assert_eq!(client.record(b"never"), None);
    client.settle(7, b"<state>");
    assert_eq!(keeper.content(), b"");
    client.set_recording(true);
    assert_eq!(client.fed(), 7);
    client.record(b"again");
    assert_eq!(keeper.content(), b"again");
}

#[test]
fn a_flood_keeps_its_last_bytes_whole_and_its_memory_small() {
    let (keeper, client) = pair();
    client.record(b"old\n");
    client.settle(4, b"<state>");
    let mut sent = Vec::new();
    for number in 0..40_000 {
        sent.extend_from_slice(format!("line {number} {}\n", "x".repeat(500)).as_bytes());
        if sent.len() > 60_000 {
            client.record(&sent);
            sent.clear();
        }
    }
    client.record(b"last\n");
    let kept = keeper.content();
    assert!(kept.starts_with(b"line "));
    assert!(kept.ends_with(b"last\n"));
    let text = String::from_utf8(kept).expect("text");
    let numbers: Vec<u32> = text
        .lines()
        .filter_map(|line| line.split(' ').nth(1)?.parse().ok())
        .collect();
    assert!(numbers.windows(2).all(|pair| pair[1] == pair[0] + 1));
    let length = text.len() as u64;
    assert!(length > KEPT_BYTES - 64 * 1024 && length <= KEPT_BYTES + SLACK);
    #[cfg(unix)]
    assert!(held_bytes(&client.store) <= MOST_HELD);
    client.settle(client.head().expect("a head").end, b"");
    #[cfg(target_os = "linux")]
    assert!(held_bytes(&client.store) <= 16 * 4096);
}

#[test]
fn damaged_heads_are_read_as_empty() {
    let journal = Journal::create().expect("a journal");
    let good = Head {
        start: 5,
        end: 9,
        slot: 1,
        prelude: 3,
    };
    assert_eq!(Head::parse(&good.bytes()), Some(good));
    let bad = [
        Head { start: 10, ..good },
        Head { slot: 2, ..good },
        Head {
            prelude: SLOT + 1,
            ..good
        },
        Head {
            end: 5 + KEPT_BYTES + SLACK + 1,
            ..good
        },
        Head {
            start: u64::MAX - 1,
            end: u64::MAX,
            ..good
        },
    ];
    for head in bad {
        assert_eq!(Head::parse(&head.bytes()), None, "{head:?}");
        journal.write_head(head).expect("written");
        assert_eq!(journal.content(), b"");
    }
    let mut bytes = good.bytes();
    assert_eq!(bytes[..8], MAGIC.to_le_bytes());
    bytes[0] ^= 1;
    assert_eq!(Head::parse(&bytes), None);
    assert_eq!(Head::parse(&[0; HEAD_LEN]), None);
    journal.record(b"goes on");
    assert_eq!(journal.content(), b"goes on");
}

fn random_below(state: &mut u64, limit: usize) -> usize {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state % limit as u64) as usize
}

#[test]
fn any_mix_of_writes_and_saves_reads_back_whole() {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let seed = now.map_or(1, |now| now.as_nanos() as u64 | 1);
    println!("seed {seed}");
    let mut state = seed;
    let mut below = |limit| random_below(&mut state, limit);
    let (keeper, client) = pair();
    let mut said = Vec::new();
    for round in 0..900 {
        let (writer, reader) = match below(2) {
            0 => (&keeper, &client),
            _ => (&client, &keeper),
        };
        let (first, longest) = (below(251), [9, 5000, 65_536][below(3)]);
        let piece = (first..first + below(longest)).map(|value| (value % 251) as u8);
        let before = said.len();
        said.extend(piece);
        let end = writer.record(&said[before..]).expect("recorded");
        if below(300) == 0 {
            let left = below(said.len().min(1 << 20) + 1);
            writer.settle(end - left as u64, STATE);
            said.drain(..said.len() - left);
        }
        if below(5) == 0 {
            let content = reader.content();
            let text = content.strip_prefix(STATE).unwrap_or(&content);
            assert!(said.ends_with(text), "seed {seed}, round {round}");
            let whole = text.len() == said.len();
            let most = text.len() as u64 >= KEPT_BYTES - CUT_SEARCH as u64;
            assert!(whole || most, "seed {seed}, round {round}: {}", text.len());
        }
    }
}
