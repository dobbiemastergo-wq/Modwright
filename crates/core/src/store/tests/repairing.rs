use super::{
    updates::{Shop, fabric},
    *,
};

impl Shop {
    async fn repair(&self, pack: &Pack) -> Repaired {
        let store = &self.w.store;
        let broken = store.check_files(&pack.id, &quiet).unwrap();
        let repair = store.repair_files(&self.w.api, &pack.id, broken, &quiet);
        repair.await.unwrap()
    }

    async fn list_new(&self, pack: &Pack) -> Pack {
        let store = &self.w.store;
        let found = store.find_by_hand(&self.w.api, &pack.id).await.unwrap();
        let listed = store.list_by_hand(&pack.id, found.unwrap()).unwrap();
        listed.unwrap().pack
    }
}

fn titles(broken: &[Broken]) -> Vec<(&str, Problem)> {
    broken
        .iter()
        .map(|b| (b.title.as_str(), b.problem))
        .collect()
}

#[tokio::test]
async fn downloads_what_is_damaged_or_gone() {
    let mut s = Shop::new(Loader::Fabric).await;
    for id in ["a", "b", "c"] {
        s.sell(id, 1, fabric(id, "1", json!({})), json!([])).await;
    }
    let pack = s.pack_with(&["a", "b", "c"]).await;
    let fine = s.repair(&pack).await;
    assert_eq!(fine.checked, 3);
    assert!(fine.repaired.is_empty() && fine.left.is_empty());

    s.write(&pack, "mods/a-1.jar", "half");
    fs::remove_file(s.w.file(&pack, "mods/b-1.jar")).unwrap();
    let done = s.repair(&pack).await;
    assert_eq!(
        titles(&done.repaired),
        [("A", Problem::Damaged), ("B", Problem::Missing)]
    );
    assert!(done.left.is_empty());
    assert_eq!(done.pack, pack);
    assert_eq!(s.mods(&pack), ["a-1.jar", "b-1.jar", "c-1.jar"]);
    assert!(s.repair(&pack).await.repaired.is_empty());
    s.w.assert_tidy();
}

#[tokio::test]
async fn repairs_the_rest_when_one_is_no_longer_offered() {
    let mut s = Shop::new(Loader::Fabric).await;
    s.sell("a", 1, fabric("a", "1", json!({})), json!([])).await;
    s.sell("b", 1, fabric("b", "1", json!({})), json!([])).await;
    let mut pack = s.pack_with(&["a", "b"]).await;
    pack.files[0].url = format!("{}/files/gone.jar", s.w.server.uri());
    write_pack(&s.folder(&pack), &pack).unwrap();
    s.write(&pack, "mods/a-1.jar", "half");
    s.write(&pack, "mods/b-1.jar", "half");
    let done = s.repair(&pack).await;
    assert_eq!(titles(&done.repaired), [("B", Problem::Damaged)]);
    assert!(done.left[0].why.as_ref().unwrap().contains("removed"));
    assert_eq!(s.read(&pack, "mods/a-1.jar").unwrap(), "half");
}

#[tokio::test]
async fn asks_for_the_players_own_files() {
    let s = Shop::new(Loader::Fabric).await;
    s.open().await;
    let pack = s.pack_with(&[]).await;
    let mine = fabric("mine", "1", json!({}));
    fs::create_dir_all(s.w.file(&pack, "mods")).unwrap();
    fs::write(s.w.file(&pack, "mods/mine.jar"), &mine).unwrap();
    s.list_new(&pack).await;
    fs::write(s.w.file(&pack, "mods/mine.jar"), &mine[..40]).unwrap();
    // Opening the pack lists it as it is now, but it is still damaged.
    s.list_new(&pack).await;
    let done = s.repair(&pack).await;
    assert_eq!(titles(&done.left), [("mine.jar", Problem::Damaged)]);
    assert_eq!(done.left[0].why, None);

    let store = &s.w.store;
    let file = s.w.dir.path().join("download.jar");
    fs::write(&file, "no").unwrap();
    let path = "mods/mine.jar";
    let replace = store.replace_file(&s.w.api, &pack.id, path, &file);
    assert!(replace.await.is_err());
    fs::write(&file, &mine).unwrap();
    let replace = store.replace_file(&s.w.api, &pack.id, path, &file);
    let now = replace.await.unwrap();
    assert_eq!(now.files.len(), 1);
    assert_eq!(now.files[0].title, "mine");
    assert_eq!(s.mods(&pack), ["mine.jar"]);
    assert!(store.check_files(&pack.id, &quiet).unwrap().is_empty());
    s.w.assert_tidy();
}

#[tokio::test]
async fn finds_the_players_own_files_in_backups_and_other_packs() {
    let s = Shop::new(Loader::Fabric).await;
    s.open().await;
    let pack = s.pack_with(&[]).await;
    fs::create_dir_all(s.w.file(&pack, "mods")).unwrap();
    for id in ["x", "y"] {
        let body = fabric(id, "1", json!({}));
        fs::write(s.w.file(&pack, &format!("mods/{id}.jar")), body).unwrap();
    }
    let listed = s.list_new(&pack).await;
    let store = &s.w.store;
    store.back_up(&pack.id).unwrap();
    s.write(&pack, "mods/x.jar", "half");
    s.list_new(&pack).await;
    let done = s.repair(&pack).await;
    assert_eq!(done.repaired.len(), 1, "{:?}", done.left);
    assert_eq!(done.pack, listed);

    let copy = store.copy_pack(&pack.id, "Copy", false, &quiet);
    let copy = copy.await.unwrap();
    fs::remove_file(s.w.file(&copy, "mods/y.jar")).unwrap();
    let done = s.repair(&copy).await;
    assert_eq!(titles(&done.repaired), [("y", Problem::Missing)]);
    s.w.assert_tidy();
}

#[tokio::test]
async fn a_file_that_was_switched_off_by_hand_is_not_missing() {
    let mut s = Shop::new(Loader::Fabric).await;
    s.sell("a", 1, fabric("a", "1", json!({})), json!([])).await;
    let pack = s.pack_with(&["a"]).await;
    let (on, off) = ("mods/a-1.jar", "mods/a-1.jar.disabled");
    fs::rename(s.w.file(&pack, on), s.w.file(&pack, off)).unwrap();
    assert!(s.repair(&pack).await.repaired.is_empty());
    assert_eq!(s.mods(&pack), ["a-1.jar.disabled"]);
}
