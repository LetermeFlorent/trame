use trame::desk::{Desk, Placement};
use trame::workspace::{Edge, TabPlace};

use super::{NOTHING, add, names, press};
use crate::random::Random;
use crate::support::desk;

const RUNS: usize = 400;
const STEPS: usize = 60;
const KEPT: usize = 10;

struct Closed {
    name: String,
    place: TabPlace,
}

fn closed(desk: &Desk, index: usize) -> Closed {
    let tab = desk.workspace.tabs()[index];
    Closed {
        name: names(desk)[index].to_owned(),
        place: desk.workspace.place_of(tab).expect("a place"),
    }
}

fn expected_place(desk: &Desk, wanted: TabPlace) -> TabPlace {
    let home = desk.workspace.instance_index(wanted.instance);
    let instance = &desk.workspace.instances[home.unwrap_or(desk.workspace.active)];
    let (pane, index) = match instance.panes.get(&wanted.pane) {
        Some(pane) => (wanted.pane, wanted.index.min(pane.tabs.len())),
        None => {
            let pane = instance.active().expect("an active pane");
            (instance.active_pane, pane.tabs.len())
        }
    };
    TabPlace {
        instance: instance.id,
        pane,
        index,
    }
}

fn check_reopen(desk: &mut Desk, list: &mut Vec<Closed>, context: &str) {
    let before = desk.workspace.clone();
    let Some(closed) = list.pop() else {
        assert_eq!(press(desk), NOTHING, "{context}");
        assert_eq!(desk.workspace, before, "{context}");
        return;
    };
    let place = expected_place(desk, closed.place);
    assert_ne!(press(desk), NOTHING, "{context}");
    let tab = desk.workspace.active_tab().expect("the reopened tab");
    let name = desk.workspace.tab_name(tab).unwrap_or_default();
    assert_eq!(name, closed.name, "{context}");
    assert_eq!(desk.workspace.place_of(tab), Some(place), "{context}");
    let mut others = desk.workspace.tabs();
    others.retain(|other| *other != tab);
    assert_eq!(others, before.tabs(), "{context}");
}

#[test]
fn every_mix_of_opening_closing_and_reopening_gives_the_right_tab_back() {
    let mut random = Random::from_clock();
    for run in 0..RUNS {
        let mut desk = desk();
        let mut list: Vec<Closed> = Vec::new();
        add(&mut desk, Placement::Tab, "first");
        for step in 0..STEPS {
            let context = format!("seed {} run {run} step {step}", random.seed);
            let tabs = desk.workspace.tabs();
            let picked = random.below(tabs.len());
            match random.below(12) {
                0..=3 => {
                    let placement = match random.below(4) {
                        0 => Placement::Instance,
                        1 => Placement::Split(Edge::Right),
                        _ => Placement::Tab,
                    };
                    add(&mut desk, placement, &context);
                }
                4..=6 => {
                    list.push(closed(&desk, picked));
                    let _ = desk.close_tab(false, tabs[picked]);
                }
                7 if desk.workspace.instances.len() > 1 => {
                    let index = random.below(desk.workspace.instances.len());
                    let instance = desk.workspace.instances[index].clone();
                    let inside = (0..tabs.len()).filter(|at| instance.find(tabs[*at]).is_some());
                    let gone: Vec<Closed> = inside.map(|at| closed(&desk, at)).collect();
                    list.extend(gone.into_iter().take(KEPT).rev());
                    let _ = desk.close_instance(instance.id);
                }
                8 => desk.workspace.activate_tab(tabs[picked]),
                _ => check_reopen(&mut desk, &mut list, &context),
            }
            let extra = list.len().saturating_sub(KEPT);
            list.drain(..extra);
        }
    }
}
