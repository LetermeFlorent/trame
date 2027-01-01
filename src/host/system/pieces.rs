use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub number: usize,
    pub name: Rc<str>,
}

pub struct Label {
    pub name: String,
    pub address: String,
}

pub fn numbered<T>(list: &[T], label: impl Fn(&T) -> Label) -> Vec<Option<Piece>> {
    if list.len() < 2 {
        return list.iter().map(|_| None).collect();
    }
    let labels: Vec<Label> = list.iter().map(label).collect();
    let twice = |name: &str| labels.iter().filter(|label| label.name == name).count() > 1;
    let piece = |(index, label): (usize, &Label)| {
        let name = match twice(&label.name) {
            true => format!("{} ({})", label.name, label.address).into(),
            false => label.name.as_str().into(),
        };
        let number = index + 1;
        Some(Piece { number, name })
    };
    labels.iter().enumerate().map(piece).collect()
}
