//! What happens when other things go on during a download, or when it is stopped.

use std::time::Duration;

use super::{
    updates::{Shop, fabric},
    *,
};
use crate::{Stop, Wanted};

impl World {
    async fn prepare(&self, pack: &Pack, project: &str, earlier: Option<Adding>) -> Adding {
        let wanted = Wanted::new(Kind::Mod, project);
        self.store
            .prepare_add(&self.api, &pack.id, wanted, false, earlier, &quiet)
            .await
            .unwrap()
    }

    /// Makes the download of a mod take far longer than a test.
    async fn never_finish(&self, project: &str) {
        let slow = ResponseTemplate::new(200).set_delay(Duration::from_secs(60));
        Mock::given(path(format!("/files/{project}.jar")))
            .respond_with(slow)
            .with_priority(1)
            .mount(&self.server)
            .await;
    }

    async fn downloads_of(&self, project: &str) -> usize {
        let all = self.server.received_requests().await.unwrap();
        let at = format!("/files/{project}.jar");
        all.iter().filter(|r| r.url.path() == at).count()
    }
}

#[tokio::test]
async fn adds_a_mod_to_a_pack_that_changed_during_the_download() {
    let w = World::new().await;
    w.titles(&["a", "b", "c"]).await;
    w.publish("a", json!([needs("c")])).await;
    w.publish("b", json!([needs("c")])).await;
    w.publish("c", json!([])).await;
    let pack = w.pack().await;

    let a = w.prepare(&pack, "a", None).await;
    let b = w.prepare(&pack, "b", None).await;
    assert!(w.store.finish_add(&a).unwrap().is_some());
    // Now C is there already, so what was worked out for B is wrong.
    assert!(w.store.finish_add(&b).unwrap().is_none());
    assert_eq!(w.store.get(&pack.id).unwrap().files.len(), 2);

    let b = w.prepare(&pack, "b", Some(b)).await;
    let added = w.store.finish_add(&b).unwrap().unwrap();
    assert_eq!(added.pack.files.len(), 3);
    assert!(added.also_added.is_empty());
    assert_eq!(w.downloads_of("b").await, 1, "it isn't downloaded twice");
    drop((a, b));
    w.assert_tidy();
}

#[tokio::test]
async fn leaves_nothing_behind_when_a_download_is_stopped() {
    let w = World::new().await;
    w.titles(&["a", "b"]).await;
    w.publish("a", json!([needs("b")])).await;
    w.publish("b", json!([])).await;
    w.never_finish("a").await;
    let pack = w.pack().await;

    let add = w.store.add(&w.api, &pack.id, Kind::Mod, "a", false, &quiet);
    let stopped = tokio::time::timeout(Duration::from_millis(500), add).await;
    assert!(stopped.is_err());
    assert_eq!(w.downloads_of("a").await, 1, "it was busy downloading");
    assert_eq!(w.store.get(&pack.id).unwrap(), pack);
    assert!(!w.file(&pack, "mods/b.jar").exists());
    w.assert_tidy();
}

#[tokio::test]
async fn undoes_an_update_that_is_stopped_during_its_backup() {
    let mut s = Shop::new(Loader::Fabric).await;
    for version in 1..=2 {
        let jar = fabric("a", &format!("{version}.0"), json!({}));
        s.sell("a", version, jar, json!([])).await;
        if version == 1 {
            s.pack_with(&["a"]).await;
        }
    }
    let pack = s.w.store.list().unwrap().packs.remove(0);
    s.write(&pack, "saves/Home/level.dat", "my world");
    s.open().await;
    assert_eq!(s.check(&pack).await.updates.len(), 1);

    let stop = Stop::default();
    stop.stop();
    let update = stop.during(|| s.apply(&pack, &["mods/a-1.jar"]));
    assert!(matches!(update, Err(Error::Stopped)), "{update:?}");
    assert_eq!(s.w.store.get(&pack.id).unwrap(), pack);
    assert_eq!(s.mods(&pack), ["a-1.jar"]);
    assert!(s.w.store.backups(&pack.id).unwrap().is_empty());
    let folder = s.w.store.game_folder(&pack.id).unwrap();
    assert!(!folder.with_file_name(".swap").exists());

    // The check still counts, and what comes later isn't stopped.
    s.apply(&pack, &["mods/a-1.jar"]).unwrap();
    assert_eq!(s.mods(&pack), ["a-2.jar"]);
    let backup = &s.w.store.backups(&pack.id).unwrap()[0];
    let back = stop.during(|| s.w.store.restore(&pack.id, &backup.id, true));
    assert!(matches!(back, Err(Error::Stopped)));
    assert_eq!(s.mods(&pack), ["a-2.jar"]);
    assert_eq!(s.w.store.backups(&pack.id).unwrap().len(), 1);
}

#[tokio::test]
async fn keeps_others_away_from_a_pack_that_is_being_changed() {
    let w = World::new().await;
    let (pack, other) = (w.pack().await, w.pack().await);
    let claimed = w.store.claim(&pack.id).unwrap();
    assert!(w.store.claim(&pack.id).is_err());
    assert!(w.store.rename(&pack.id, "New").is_err());
    assert!(w.store.delete(&pack.id).is_err());
    assert!(w.store.clone().back_up(&pack.id).is_err());
    assert_eq!(
        w.store.list().unwrap().packs.len(),
        2,
        "reading still works"
    );
    w.store.rename(&other.id, "New").unwrap();
    claimed.back_up(&pack.id).unwrap();

    drop(claimed);
    w.store.check_free(&pack.id).unwrap();
    w.store.rename(&pack.id, "New").unwrap();
}
