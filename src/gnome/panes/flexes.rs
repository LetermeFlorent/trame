use trame::workspace::Node;

pub fn structure(node: &Node) -> Node {
    match node {
        Node::Pane(id) => Node::Pane(*id),
        Node::Split { axis, children, .. } => Node::Split {
            axis: *axis,
            children: children.iter().map(structure).collect(),
            flexes: Vec::new(),
            pinned: Vec::new(),
        },
    }
}

pub fn same_shape(kept: &Node, live: &Node) -> bool {
    match (kept, live) {
        (Node::Pane(a), Node::Pane(b)) => a == b,
        (
            Node::Split { axis, children, .. },
            Node::Split {
                axis: live_axis,
                children: live_children,
                ..
            },
        ) => {
            axis == live_axis
                && children.len() == live_children.len()
                && children
                    .iter()
                    .zip(live_children)
                    .all(|(a, b)| same_shape(a, b))
        }
        _ => false,
    }
}

pub fn set_share(flexes: &mut [f32], pinned: &mut Vec<bool>, index: usize, share: f32) {
    let Some((first, tail)) = flexes.get_mut(index..).and_then(<[f32]>::split_first_mut) else {
        return;
    };
    let rest: f32 = tail.iter().sum();
    let total = *first + rest;
    if tail.is_empty() || rest <= 0.0 {
        return;
    }
    *first = total * share.clamp(0.0, 1.0);
    let scale = (total - *first) / rest;
    tail.iter_mut().for_each(|flex| *flex *= scale);
    if pinned.len() != flexes.len() {
        pinned.clear();
        pinned.resize(flexes.len(), false);
    }
    pinned[index] = true;
    pinned[index + 1] = true;
}
