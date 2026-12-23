//! Finding the mod that breaks a pack. Halving itself is tested in `halving`.

use super::{
    updates::{Shop, fabric, jar},
    *,
};
use crate::{Answer, Search, SearchStep, SearchedMod, level::tests::write as write_level};

impl Shop {
    fn world(&self, pack: &Pack, name: &str, region: &str) {
        self.write(pack, &format!("saves/{name}/region/r.0.0.mca"), region);
        let level = self.w.file(pack, &format!("saves/{name}/level.dat"));
        write_level(&level, name);
    }

    fn region(&self, pack: &Pack, name: &str) -> Option<String> {
        self.read(pack, &format!("saves/{name}/region/r.0.0.mca"))
    }

    fn saves(&self, pack: &Pack) -> Vec<String> {
        backups::folders_in(&self.w.file(pack, "saves")).unwrap()
    }

    /// Answers until the search is done, as if this mod is to blame.
    fn find(&self, pack: &Pack, mut search: Search, bad: &str) -> Search {
        while !matches!(search.step, SearchStep::Found | SearchStep::NotAMod) {
            let is_on = self.mods(pack).iter().any(|m| m == bad);
            let answer = if is_on { Answer::Happens } else { Answer::Fine };
            search = self.w.store.answer_search(&pack.id, answer).unwrap();
        }
        search
    }
}

fn titles(mods: &[SearchedMod]) -> Vec<&str> {
    mods.iter().map(|m| m.title.as_str()).collect()
}

/// Six mods, of which `b` needs `a` on Modrinth and `d` needs `c` in its own file.
async fn shop() -> (Shop, Pack) {
    let mut s = Shop::new(Loader::Fabric).await;
    for (project, rules, deps) in [
        ("a", json!({}), json!([])),
        ("b", json!({}), json!([needs("a")])),
        ("c", json!({}), json!([])),
        (
            "d",
            json!({ "depends": { "c": "*", "minecraft": "*" } }),
            json!([]),
        ),
        ("e", json!({}), json!([])),
        ("f", json!({}), json!([])),
    ] {
        s.sell(project, 1, fabric(project, "1.0", rules), deps)
            .await;
    }
    let pack = s.pack_with(&["a", "b", "c", "d", "e", "f"]).await;
    s.world(&pack, "Home", "mine");
    s.world(&pack, "Farm", "cows");
    s.write(&pack, "config/a.toml", "own");
    s.write(&pack, "options.txt", "key_a:x");
    (s, pack)
}

#[tokio::test]
async fn finds_the_mod_and_puts_everything_back() {
    let (s, pack) = shop().await;
    let store = &s.w.store;
    let mods = s.mods(&pack);
    let search = store.start_search(&pack.id, Some("Home".into())).unwrap();
    assert_eq!((search.step, search.total), (SearchStep::Halve, 6));
    assert!(search.ready && !search.off.is_empty());
    assert_eq!(s.mods(&pack).len() + search.off.len(), 6);
    assert_eq!(s.saves(&pack), ["Home"], "the other world is out of reach");

    // What happens in the game while mods are off.
    s.world(&pack, "Home", "holes");
    s.world(&pack, "New", "test");
    s.write(&pack, "config/a.toml", "reset");
    s.write(&pack, "options.txt", "");
    assert!(s.mods(&pack).contains(&"c-1.jar".into()));
    let search = store.answer_search(&pack.id, Answer::Happens).unwrap();
    assert_eq!(s.saves(&pack), ["Home"]);
    assert_eq!(s.region(&pack, "Home").unwrap(), "mine", "a fresh copy");
    s.world(&pack, "Home", "holes");

    let search = s.find(&pack, search, "c-1.jar");
    assert_eq!(search.step, SearchStep::Found);
    assert_eq!(titles(&search.found), ["C"]);
    assert_eq!(titles(&search.dependents), ["D"]);
    assert!(search.sure);

    let after = store.end_search(&pack.id, false).unwrap();
    assert_eq!(after, pack);
    assert_eq!(s.mods(&pack), mods);
    assert_eq!(s.saves(&pack), ["Farm", "Home"]);
    assert_eq!(s.region(&pack, "Home").unwrap(), "mine");
    assert_eq!(s.read(&pack, "config/a.toml").unwrap(), "own");
    assert_eq!(s.read(&pack, "options.txt").unwrap(), "key_a:x");
    assert!(store.search(&pack.id).unwrap().is_none());
    assert_eq!(backups::folders_in(&s.folder(&pack)).unwrap(), ["files"]);
}

#[tokio::test]
async fn switches_the_found_mod_off() {
    let (s, pack) = shop().await;
    let store = &s.w.store;
    // Put in the folder by hand, and only its own file says what it needs.
    let own = fabric(
        "own",
        "1.0",
        json!({ "name": "Own", "depends": { "c": "*" } }),
    );
    fs::write(s.w.file(&pack, "mods/own.jar"), own).unwrap();
    let search = store.start_search(&pack.id, None).unwrap();
    assert_eq!(search.total, 7);
    assert!(s.saves(&pack).is_empty());

    let search = s.find(&pack, search, "c-1.jar");
    assert_eq!(titles(&search.found), ["C"]);
    let after = store.end_search(&pack.id, true).unwrap();
    let off: Vec<_> = after.files.iter().filter(|f| !f.is_on()).collect();
    assert_eq!(off.len(), 2, "C, and D which needs it");
    let mods = s.mods(&pack);
    let off: Vec<_> = mods.iter().filter(|m| m.ends_with(".disabled")).collect();
    assert_eq!(
        off,
        ["c-1.jar.disabled", "d-1.jar.disabled", "own.jar.disabled"]
    );
    assert_eq!(s.saves(&pack), ["Farm", "Home"]);
}

#[tokio::test]
async fn survives_being_closed_at_any_moment() {
    let (s, pack) = shop().await;
    let folder = s.folder(&pack);
    let started =
        s.w.store
            .start_search(&pack.id, Some("Home".into()))
            .unwrap();

    // Closed normally: it is still going on after opening the app again.
    let store = Store::open(s.w.dir.path().join("packs")).unwrap();
    let search = store.search(&pack.id).unwrap().unwrap();
    assert_eq!(titles(&search.off), titles(&started.off));

    // Cut short while the next try was prepared: one mod was moved, no world yet.
    let state = folder.join("search/search.json");
    let change = |from: &str, to: &str| {
        let text = fs::read_to_string(&state).unwrap();
        assert!(text.contains(from), "{text}");
        fs::write(&state, text.replace(from, to)).unwrap();
    };
    change("\"ready\":true", "\"ready\":false");
    let one = s.mods(&pack).remove(0);
    fs::rename(
        s.w.file(&pack, &format!("mods/{one}")),
        folder.join("search/mods").join(&one),
    )
    .unwrap();
    fs::remove_dir_all(s.w.file(&pack, "saves")).unwrap();
    assert!(!store.search(&pack.id).unwrap().unwrap().ready);
    let search = store.resume_search(&pack.id).unwrap();
    assert!(search.ready && s.mods(&pack).contains(&one));
    assert_eq!(s.region(&pack, "Home").unwrap(), "mine");

    // Cut short while everything was put back: the worlds are already there.
    change("\"ending\":false", "\"ending\":true");
    fs::remove_dir_all(s.w.file(&pack, "saves")).unwrap();
    fs::rename(folder.join("search/saves"), s.w.file(&pack, "saves")).unwrap();
    assert!(store.search(&pack.id).unwrap().unwrap().ending);
    assert!(store.answer_search(&pack.id, Answer::Fine).is_err());
    assert_eq!(s.saves(&pack), ["Farm", "Home"]);
    store.end_search(&pack.id, false).unwrap();
    assert_eq!(s.saves(&pack), ["Farm", "Home"]);
    assert_eq!(s.mods(&pack).len(), 6);
    assert_eq!(s.read(&pack, "config/a.toml").unwrap(), "own");
}

#[tokio::test]
async fn answers_can_be_taken_back() {
    let (s, pack) = shop().await;
    let store = &s.w.store;
    let first = store.start_search(&pack.id, None).unwrap();
    assert!(store.undo_answer(&pack.id).is_err());
    let second = store.answer_search(&pack.id, Answer::Happens).unwrap();
    assert_ne!(titles(&first.off), titles(&second.off));
    let back = store.undo_answer(&pack.id).unwrap();
    assert_eq!((back.played, titles(&back.off)), (0, titles(&first.off)));
    assert_eq!(s.mods(&pack).len() + back.off.len(), 6);
}

#[tokio::test]
async fn starts_with_the_mod_a_crash_points_at() {
    let (s, pack) = shop().await;
    let report = "Description: Oops\n\nx, provided by 'c'\n";
    s.write(&pack, "crash-reports/crash-1.txt", report);
    let search = s.w.store.start_search(&pack.id, None).unwrap();
    assert_eq!(titles(&search.off), ["C", "D"]);
}

#[tokio::test]
async fn nothing_else_changes_the_pack_during_a_search() {
    let (s, pack) = shop().await;
    let store = &s.w.store;
    let id = &pack.id;
    store.start_search(id, None).unwrap();
    let path = pack.files[0].path.clone();
    for error in [
        store.start_search(id, None).unwrap_err(),
        store.switch(id, &[path], false).unwrap_err(),
        store.back_up(id).unwrap_err(),
        store.back_up_world(id, "Home").unwrap_err(),
        store.delete(id).unwrap_err(),
        store.share(&s.w.api, id).await.unwrap_err(),
        store
            .export(&s.w.api, id, &s.w.dir.path().join("x.mrpack"))
            .unwrap_err(),
    ] {
        assert!(
            error.to_string().contains("finding the broken mod"),
            "{error}"
        );
    }
}

#[tokio::test]
async fn needs_mods_and_a_world_that_exists() {
    let (s, pack) = shop().await;
    let gone = s.w.store.start_search(&pack.id, Some("../Home".into()));
    assert!(gone.is_err());
    let empty = s.w.pack().await;
    fs::create_dir_all(s.w.file(&empty, "mods")).unwrap();
    fs::write(s.w.file(&empty, "mods/x.jar.disabled"), jar(&[])).unwrap();
    assert!(s.w.store.start_search(&empty.id, None).is_err());
    assert!(s.w.store.search(&empty.id).unwrap().is_none());
}
