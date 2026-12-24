use super::*;
use crate::Item;

#[tokio::test]
async fn remembers_favourites() {
    let w = World::new().await;
    let item = |id: &str, title: &str| Item {
        project_id: id.into(),
        kind: Kind::Mod,
        title: title.into(),
        icon_url: None,
    };
    assert!(w.store.favourites().unwrap().is_empty());
    w.store.set_favourite(item("a", "A"), true).unwrap();
    w.store.set_favourite(item("b", "B"), true).unwrap();
    // The same one again doesn't make two.
    let all = w.store.set_favourite(item("a", "New name"), true).unwrap();
    assert_eq!(all, [item("b", "B"), item("a", "New name")]);
    w.store.set_favourite(item("b", "B"), false).unwrap();

    let again = Store::open(w.dir.path().join("packs")).unwrap();
    assert_eq!(again.favourites().unwrap(), [item("a", "New name")]);
    assert!(w.store.list().unwrap().unreadable.is_empty());
}
