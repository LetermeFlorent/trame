use std::collections::HashMap;
use std::rc::Rc;

const MOST_FOLDED: usize = 4096;

pub struct Ruler<'a> {
    pub room: f32,
    pub rows: usize,
    pub advance: &'a mut dyn FnMut(char) -> f32,
}

impl Ruler<'_> {
    pub(super) fn width(&mut self, text: &str) -> f32 {
        text.chars().map(|c| (self.advance)(c)).sum()
    }

    pub(super) fn nearest(&mut self, text: &str, wanted: f32) -> usize {
        let mut x = 0.0;
        for (index, c) in text.char_indices() {
            let step = (self.advance)(c);
            if x + step / 2.0 > wanted {
                return index;
            }
            x += step;
        }
        text.len()
    }
}

#[derive(Debug, Default)]
pub(super) struct Folds {
    room: f32,
    starts: HashMap<usize, Rc<[usize]>>,
}

impl Folds {
    pub(super) fn starts(&mut self, line: usize, text: &str, ruler: &mut Ruler) -> Rc<[usize]> {
        if self.room != ruler.room || self.starts.len() > MOST_FOLDED {
            self.room = ruler.room;
            self.starts.clear();
        }
        self.starts
            .entry(line)
            .or_insert_with(|| fold(text, ruler).into())
            .clone()
    }

    pub(super) fn forget(&mut self, line: usize) {
        self.starts.remove(&line);
    }

    pub(super) fn clear(&mut self) {
        self.starts.clear();
    }
}

pub(super) fn fold(line: &str, ruler: &mut Ruler) -> Vec<usize> {
    let mut starts = vec![0];
    let mut start = 0;
    let mut width = 0.0;
    let mut word = None;
    for (index, c) in line.char_indices() {
        let step = (ruler.advance)(c);
        while width + step > ruler.room && index > start {
            let kept = word.take().filter(|_| !c.is_whitespace());
            let (cut, used) = kept.unwrap_or((index, width));
            starts.push(cut);
            start = cut;
            width -= used;
        }
        width += step;
        if c.is_whitespace() {
            word = Some((index + c.len_utf8(), width));
        }
    }
    starts
}
