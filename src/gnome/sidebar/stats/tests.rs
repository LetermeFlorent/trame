use adw::prelude::*;
use trame::host::system::{Piece, Reading, Stat, Strain};
use trame::locale::Language;

use super::Stats;
use super::order::around_kind;
use crate::gnome::actions::tests::with_gtk;

fn reading(stat: Stat, piece: Option<(usize, &str)>) -> Reading {
    Reading {
        stat,
        piece: piece.map(|(number, name)| Piece {
            number,
            name: name.into(),
        }),
        text: "5 %".into(),
        levels: vec![0.05],
        strain: Strain::Calm,
    }
}

fn written(stats: &Stats) -> Vec<(String, Option<String>)> {
    let lines = stats.lines.borrow();
    let texts = lines.iter().map(|line| {
        let words = line
            .widget
            .first_child()
            .and_then(|words| words.first_child());
        let label = words.and_downcast::<gtk::Label>().expect("a name");
        let hover = line.widget.tooltip_text().map(Into::into);
        (label.text().into(), hover)
    });
    texts.collect()
}

#[test]
fn each_card_has_its_line_and_its_name_on_hover() {
    with_gtk(|| {
        let strings = Language::English.strings();
        let stats = Stats::new();
        let plain = |name: &str| (name.to_owned(), None);
        let named = |name: &str, hover: &str| (name.to_owned(), Some(hover.to_owned()));
        let cpu = || reading(Stat::Cpu, None);
        let first = || reading(Stat::Gpu, Some((1, "Big")));

        stats.fill(&[cpu(), reading(Stat::Gpu, None)], strings);
        assert_eq!(written(&stats), [plain("CPU"), plain("GPU")]);

        let second = reading(Stat::Gpu, Some((2, "Small")));
        stats.fill(&[cpu(), first(), second], strings);
        let both = [plain("CPU"), named("GPU 1", "Big"), named("GPU 2", "Small")];
        assert_eq!(written(&stats), both);

        let kept = stats.lines.borrow()[2].widget.clone();
        let swapped = reading(Stat::Gpu, Some((2, "Other")));
        stats.fill(&[cpu(), first(), swapped], strings);
        assert_eq!(written(&stats)[2], named("GPU 2", "Other"));
        assert_eq!(stats.lines.borrow()[2].widget, kept);

        stats.fill(&[reading(Stat::Gpu, None)], strings);
        assert_eq!(written(&stats), [plain("GPU")]);
        stats.fill(&[], strings);
        assert!(written(&stats).is_empty());
        assert!(stats.widget.first_child().is_none());
    });
}

#[test]
fn a_dragged_figure_never_lands_between_two_cards() {
    use Stat::{Cpu, Gpu, Swap};
    let stats = [Cpu, Gpu, Gpu, Gpu, Swap];
    for (spot, landed) in [
        ((0, false), (0, false)),
        ((0, true), (0, true)),
        ((1, false), (1, false)),
        ((1, true), (1, false)),
        ((2, false), (1, false)),
        ((2, true), (3, true)),
        ((3, false), (3, true)),
        ((3, true), (3, true)),
        ((4, false), (4, false)),
        ((4, true), (4, true)),
    ] {
        assert_eq!(around_kind(&stats, spot), landed, "{spot:?}");
    }
}
