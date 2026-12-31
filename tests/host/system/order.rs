use trame::host::system::{Shown, Stat};

use crate::random::Random;

fn shown() -> Shown {
    Shown::of([Stat::Cpu, Stat::Memory, Stat::Swap, Stat::Disk])
}

#[test]
fn a_line_lands_above_or_below_another() {
    use Stat::{Cpu, Disk, Gpu, Memory, Swap};
    let (above, below) = (false, true);
    let unchanged = [Cpu, Memory, Swap, Disk];
    for (stat, beside, side, order) in [
        (Disk, Cpu, above, [Disk, Cpu, Memory, Swap]),
        (Cpu, Disk, below, [Memory, Swap, Disk, Cpu]),
        (Cpu, Swap, above, [Memory, Cpu, Swap, Disk]),
        (Swap, Cpu, below, [Cpu, Swap, Memory, Disk]),
        (Cpu, Cpu, below, unchanged),
        (Gpu, Cpu, below, unchanged),
        (Cpu, Gpu, below, unchanged),
    ] {
        let mut list = shown();
        list.carry(stat, beside, side);
        assert_eq!(list.list(), order, "{stat:?} {beside:?} {side}");
    }
}

#[test]
fn a_figure_is_added_last_and_removed_from_anywhere() {
    let mut list = shown();
    list.flip(Stat::Gpu);
    assert_eq!(list.list().last(), Some(&Stat::Gpu));
    list.flip(Stat::Cpu);
    assert_eq!(
        list.list(),
        [Stat::Memory, Stat::Swap, Stat::Disk, Stat::Gpu]
    );
}

#[test]
fn unknown_and_repeated_names_are_dropped() {
    let read = |text: &str| serde_json::from_str::<Shown>(text).expect("reads the list");
    let list = read(r#"["swap","rocket","cpu","swap",""]"#);
    assert_eq!(list.list(), [Stat::Swap, Stat::Cpu]);
    assert!(read("[]").list().is_empty());
}

#[test]
fn moves_never_lose_or_double_a_figure_and_survive_saving() {
    let mut random = Random::from_clock();
    let mut list = Shown::of(Stat::ALL);
    for _ in 0..2_000 {
        let mut pick = || Stat::ALL[random.below(Stat::COUNT)];
        let (stat, beside) = (pick(), pick());
        let below = random.below(2) == 1;
        list.carry(stat, beside, below);
        assert_eq!(list.list().len(), Stat::COUNT);
        assert!(Stat::ALL.into_iter().all(|stat| list.has(stat)));
        let place = |wanted| list.list().iter().position(|stat| *stat == wanted);
        if stat != beside {
            let (at, next) = (place(stat).unwrap(), place(beside).unwrap());
            assert_eq!(at.abs_diff(next), 1);
            assert_eq!(at > next, below);
        }
    }
    let saved = serde_json::to_string(&list).expect("writes the list");
    assert_eq!(
        serde_json::from_str::<Shown>(&saved).expect("reads it back"),
        list
    );
}
