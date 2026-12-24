use super::{
    updates::{Shop, fabric, jar},
    *,
};
use crate::{AddedFiles, Listed};

impl Shop {
    /// Puts a file somewhere outside the pack.
    fn outside(&self, name: &str, body: &[u8]) -> PathBuf {
        let file = self.w.dir.path().join(name);
        fs::write(&file, body).unwrap();
        file
    }

    async fn drop_in(&self, pack: &Pack, files: &[PathBuf]) -> AddedFiles {
        let added = self.w.store.add_files(&self.w.api, &pack.id, files);
        added.await.unwrap()
    }

    async fn look(&self, pack: &Pack) -> Option<Listed> {
        let store = &self.w.store;
        let found = store.find_by_hand(&self.w.api, &pack.id).await.unwrap()?;
        store.list_by_hand(&pack.id, found).unwrap()
    }
}

fn paths(pack: &Pack) -> Vec<&str> {
    pack.files.iter().map(|f| f.path.as_str()).collect()
}

#[tokio::test]
async fn puts_dropped_files_where_they_belong() {
    let mut s = Shop::new(Loader::Fabric).await;
    let known = fabric("a", "1", json!({}));
    s.sell("a", 1, known.clone(), json!([])).await;
    s.open().await;
    let pack = s.pack_with(&[]).await;
    let forge = b"[[mods]]\nmodId='f'\ndisplayName='Forge mod'\nversion='1'\n";
    let files = [
        s.outside("a.jar", &known),
        s.outside("mine.jar", &fabric("mine", "1", json!({}))),
        s.outside(
            "look.zip",
            &jar(&[("pack.mcmeta", b"{}"), ("assets/a", b"")]),
        ),
        s.outside("light.zip", &jar(&[("shaders/final.fsh", b"")])),
        s.outside("forge.jar", &jar(&[("META-INF/mods.toml", forge)])),
        s.outside("data.zip", &jar(&[("pack.mcmeta", b"{}"), ("data/a", b"")])),
        s.outside("notes.txt", b"hello"),
        s.outside("half.jar", b"PK"),
    ];
    let result = s.drop_in(&pack, &files).await;
    let mut found = paths(&result.pack);
    found.sort();
    assert_eq!(
        found,
        [
            "mods/a.jar",
            "mods/forge.jar",
            "mods/mine.jar",
            "resourcepacks/look.zip",
            "shaderpacks/light.zip"
        ]
    );
    let a = result.pack.files.iter().find(|f| f.path == "mods/a.jar");
    assert_eq!(a.unwrap().project_id.as_deref(), Some("a"));
    assert_eq!(result.added.len(), 5);
    assert_eq!(result.refused.len(), 3, "{:?}", result.refused);
    assert!(result.refused[0].starts_with("data.zip is a data pack"));
    assert_eq!(result.notes.len(), 1);
    assert!(result.notes[0].contains("made for Forge"));
    assert_eq!(s.w.store.get(&pack.id).unwrap(), result.pack);
    assert!(files.iter().all(|f| f.is_file()));
    s.w.assert_tidy();
}

#[tokio::test]
async fn refuses_a_mod_that_is_there_already() {
    let mut s = Shop::new(Loader::Fabric).await;
    s.sell("a", 1, fabric("a", "1", json!({})), json!([])).await;
    let pack = s.pack_with(&["a"]).await;
    s.open().await;
    let files = [
        // By its name, and by what it says that it is.
        s.outside("a-1.jar", b"other"),
        s.outside("changed.jar", &fabric("a", "2", json!({}))),
        s.outside("b.jar", &fabric("b", "1", json!({}))),
        s.outside("b again.jar", &fabric("b", "2", json!({}))),
    ];
    let result = s.drop_in(&pack, &files).await;
    assert_eq!(result.added.len(), 1);
    assert_eq!(result.refused.len(), 3, "{:?}", result.refused);
    assert_eq!(s.mods(&pack).len(), 2);
    s.w.assert_tidy();
}

#[tokio::test]
async fn a_pack_without_a_loader_takes_no_mods() {
    let s = Shop::new(Loader::Vanilla).await;
    let pack = s.pack_with(&[]).await;
    let files = [s.outside("b.jar", &fabric("b", "1", json!({})))];
    let result = s.drop_in(&pack, &files).await;
    assert!(result.added.is_empty());
    assert!(result.refused[0].contains("no mod loader"));
}

#[tokio::test]
async fn lists_what_was_put_in_the_folder() {
    let mut s = Shop::new(Loader::Fabric).await;
    let known = fabric("b", "1", json!({}));
    s.sell("a", 1, fabric("a", "1", json!({})), json!([])).await;
    s.sell("b", 1, known.clone(), json!([])).await;
    let pack = s.pack_with(&["a"]).await;
    assert!(s.look(&pack).await.is_none());

    // Without internet the file is listed under its own name.
    fs::write(s.w.file(&pack, "mods/b.jar"), &known).unwrap();
    let listed = s.look(&pack).await.unwrap();
    assert_eq!(listed.found.len(), 1);
    assert_eq!(listed.pack.files[1].path, "mods/b.jar");
    assert_eq!(listed.pack.files[1].project_id, None);

    // Later it is recognised, and that isn't a new file.
    s.open().await;
    let listed = s.look(&pack).await.unwrap();
    assert!(listed.found.is_empty());
    assert_eq!(listed.pack.files[1].project_id.as_deref(), Some("b"));
    assert!(s.look(&pack).await.is_none());

    // A file that was switched off in the folder is still the same file.
    let (on, off) = ("mods/b.jar", "mods/b.jar.disabled");
    fs::rename(s.w.file(&pack, on), s.w.file(&pack, off)).unwrap();
    let listed = s.look(&pack).await.unwrap();
    assert!(listed.found.is_empty());
    assert_eq!(paths(&listed.pack), ["mods/a-1.jar", off]);
}

#[tokio::test]
async fn does_not_overwrite_a_pack_that_changed_meanwhile() {
    let mut s = Shop::new(Loader::Fabric).await;
    s.sell("a", 1, fabric("a", "1", json!({})), json!([])).await;
    let pack = s.pack_with(&["a"]).await;
    s.write(&pack, "mods/new.jar", "new");
    let store = &s.w.store;
    let found = store.find_by_hand(&s.w.api, &pack.id).await.unwrap();
    store.remove_file(&pack.id, "mods/a-1.jar").unwrap();
    assert!(
        store
            .list_by_hand(&pack.id, found.unwrap())
            .unwrap()
            .is_none()
    );
    assert!(store.get(&pack.id).unwrap().files.is_empty());
}
