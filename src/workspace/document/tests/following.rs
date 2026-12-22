use std::fs;

use super::super::Document;
use super::{Random, ruled, scratch};

const SEEDS: u64 = 600;

#[test]
fn a_file_changed_elsewhere_is_shown_and_can_be_undone() {
    for seed in 1..=SEEDS {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let before = random.text(60);
        let after = random.text(61) + "x";
        let path = scratch("follow.txt", before.as_bytes());
        let mut document = Document::open(&path);
        document.select_all();
        assert!(!document.follow());
        fs::write(&path, &after).unwrap();
        assert_eq!(document.follow(), before != after, "seed {seed}");
        assert_eq!(document.text(), after, "seed {seed}");
        assert_eq!(document.save_at(), None);
        document.selected_text();
        ruled(9, 3, |ruler| {
            document.reveal(ruler);
            document.arrange(ruler);
        });
        assert!(document.undo());
        assert_eq!(document.text(), before, "seed {seed}");
        drop(document);
        fs::remove_file(&path).unwrap();
    }
}

#[test]
fn a_change_above_the_caret_keeps_it_on_its_line() {
    let path = scratch("above.txt", b"a\nb\nc\nd");
    let mut document = Document::open(&path);
    document.place((2, 1), false);
    fs::write(&path, "a\nnew\nnewer\nb\nc\nd").unwrap();
    assert!(document.follow());
    assert_eq!(document.cursor(), (4, 1));
    fs::write(&path, "d").unwrap();
    assert!(document.follow());
    assert_eq!(document.cursor().0, 0);
    drop(document);
    fs::remove_file(&path).unwrap();
}

#[test]
fn unsaved_typing_is_not_replaced_and_both_versions_stay() {
    let path = scratch("both.txt", b"start");
    let kept = path.with_file_name("both.other-version-1.txt");
    let mut document = Document::open(&path);
    assert!(document.insert("mine "));
    fs::write(&path, "written elsewhere").unwrap();
    assert!(!document.follow());
    document.save().unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "mine start");
    assert_eq!(fs::read_to_string(&kept).unwrap(), "written elsewhere");
    drop(document);
    fs::remove_file(&path).unwrap();
    fs::remove_file(&kept).unwrap();
}
