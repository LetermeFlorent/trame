use super::*;

#[test]
fn visible_cwds_caches_once_when_enabled() {
    let (a, b) = (SessionId(1), SessionId(2));
    let mut n = 0;
    let cwds = visible_cwds([a, b, a], true, |id| {
        n += 1;
        (id == a).then(|| PathBuf::from("/work"))
    });
    assert_eq!(n, 2);
    assert!(cwds.len() == 2 && cwds[&a].is_some() && cwds[&b].is_none());
    assert!(visible_cwds([a], false, |_| unreachable!()).is_empty());
}
