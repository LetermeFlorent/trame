use super::FileEntry;

#[derive(Debug, PartialEq, Eq)]
pub struct Splice {
    pub at: usize,
    pub removed: usize,
    pub added: Vec<FileEntry>,
}

pub fn splices(old: &[FileEntry], new: Vec<FileEntry>) -> Vec<Splice> {
    let mut found = Vec::new();
    let mut open: Option<Splice> = None;
    let mut before = old.iter().peekable();
    let mut at = 0;
    for entry in new {
        while before.peek().is_some_and(|old| goes_before(old, &entry)) {
            before.next();
            started(&mut open, at).removed += 1;
        }
        if before.next_if(|old| **old == entry).is_some() {
            found.extend(open.take());
        } else {
            started(&mut open, at).added.push(entry);
        }
        at += 1;
    }
    let left = before.count();
    if left > 0 {
        started(&mut open, at).removed += left;
    }
    found.extend(open);
    found
}

fn started(open: &mut Option<Splice>, at: usize) -> &mut Splice {
    open.get_or_insert(Splice {
        at,
        removed: 0,
        added: Vec::new(),
    })
}

fn goes_before(old: &FileEntry, new: &FileEntry) -> bool {
    old != new && old.order() <= new.order()
}
