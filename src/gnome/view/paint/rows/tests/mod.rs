use std::cell::RefCell;

use gtk::prelude::*;
use gtk::{gdk, graphene, gsk};

use super::{Drawn, RowCache};

mod keys;

fn drawn(tone: f32) -> Drawn {
    let color = gdk::RGBA::new(tone, 0.0, 0.0, 1.0);
    let area = graphene::Rect::new(0.0, 0.0, 1.0, 1.0);
    Drawn {
        under: Some(gsk::ColorNode::new(&color, &area).upcast()),
        over: None,
    }
}

fn seen(row: &Drawn) -> Option<*mut gsk::ffi::GskRenderNode> {
    row.under.as_ref().map(gsk::RenderNode::as_ptr)
}

#[test]
fn a_row_is_drawn_once_wherever_it_goes_and_forgotten_when_gone() {
    let mut cache = RowCache::default();
    let made = RefCell::new(Vec::new());
    let mut frame = |keys: &[u64]| {
        made.borrow_mut().clear();
        let rows = cache.frame(keys, |index| {
            made.borrow_mut().push(keys[index]);
            drawn(keys[index] as f32 / 10.0)
        });
        assert_eq!(rows.len(), keys.len());
        (rows, made.borrow().clone())
    };
    let (first, made) = frame(&[1, 2, 2, 3]);
    assert_eq!(made, [1, 2, 3]);
    assert_eq!(seen(&first[1]), seen(&first[2]));
    let (second, made) = frame(&[2, 3, 4]);
    assert_eq!(made, [4]);
    assert_eq!(seen(&second[0]), seen(&first[1]));
    assert_eq!(seen(&second[1]), seen(&first[3]));
    assert_ne!(seen(&second[2]), seen(&first[0]));
    assert!(frame(&[]).1.is_empty());
    assert_eq!(frame(&[2]).1, [2]);
}
