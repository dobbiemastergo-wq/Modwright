use super::*;
use crate::share_code::{self, Contents, Entry};

const A: &str = "AAAAAAA1";
const B: &str = "BBBBBBB2";
const GONE: &str = "GGGGGGG3";

impl World {
    /// A version with an id like Modrinth's own, and its file.
    async fn release(&self, id: &str, project: &str, file: &str) -> Value {
        let mut version = self.version(project, json!([]));
        version["id"] = json!(id);
        version["files"][0]["filename"] = json!(file);
        self.publish(project, json!([])).await;
        version
    }

    /// Answers lookups by hash and by id with these versions.
    async fn knows(&self, versions: &[&Value]) {
        let by_hash: serde_json::Map<String, Value> = versions
            .iter()
            .map(|v| {
                let hash = v["files"][0]["hashes"]["sha512"].as_str().unwrap();
                (hash.to_owned(), (*v).clone())
            })
            .collect();
        Mock::given(method("POST"))
            .and(path("/version_files"))
            .respond_with(ResponseTemplate::new(200).set_body_json(by_hash))
            .mount(&self.server)
            .await;
        self.get("/versions", json!(versions)).await;
    }
}

fn code(files: &[(&str, &str)]) -> String {
    share_code::write(&Contents {
        name: "Shared".into(),
        minecraft: "1.21.1".into(),
        loader: Loader::Fabric,
        loader_version: "0.16.14".into(),
        files: files
            .iter()
            .map(|(folder, id)| Entry::new(folder, false, id).unwrap())
            .collect(),
    })
    .unwrap()
}

#[tokio::test]
async fn shares_a_pack_with_a_code() {
    let w = World::new().await;
    let a = w.release(A, "a", "a.jar").await;
    let b = w.release(B, "b", "b.jar").await;
    w.knows(&[&a, &b]).await;
    w.titles(&["a", "b"]).await;
    w.publish("a", json!([needs("b")])).await;
    let pack = w.pack().await;
    w.add(&pack, "b").await.unwrap();
    w.add(&pack, "a").await.unwrap();
    let mut saved = w.store.get(&pack.id).unwrap();
    saved.files[0].automatic = true;
    write_pack(&w.dir.path().join("packs").join(&pack.id), &saved).unwrap();
    // Put in the folder by hand: one mod Modrinth doesn't have, and a setting.
    fs::write(w.file(&pack, "mods/private.jar"), "mine").unwrap();
    fs::create_dir_all(w.file(&pack, "config")).unwrap();
    fs::write(w.file(&pack, "config/a.toml"), "x = 1").unwrap();

    let shared = w.store.share(&w.api, &pack.id).await.unwrap();
    assert_eq!(shared.left_out, ["private.jar"]);
    let copy = w
        .store
        .install_shared(&w.api, &shared.code, &quiet)
        .await
        .unwrap();

    assert_ne!(copy.id, pack.id);
    assert_eq!(copy.name, "My pack");
    assert_eq!(copy.loader_version, pack.loader_version);
    let files: Vec<_> = copy
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.title.as_str(), f.automatic))
        .collect();
    assert_eq!(
        files,
        [("mods/a.jar", "A", false), ("mods/b.jar", "B", true)]
    );
    let read = |at| fs::read_to_string(w.file(&copy, at)).ok();
    assert_eq!(read("mods/a.jar").as_deref(), Some("jar of a"));
    assert_eq!(read("mods/private.jar"), None);
    assert_eq!(w.store.get(&copy.id).unwrap(), copy);
    w.assert_tidy();
}

#[tokio::test]
async fn says_which_changed_and_missing_files_are_left_out() {
    let w = World::new().await;
    w.knows(&[]).await;
    w.publish("a", json!([])).await;
    w.publish("b", json!([])).await;
    w.titles(&["a", "b"]).await;
    let pack = w.pack().await;
    w.add(&pack, "a").await.unwrap();
    w.add(&pack, "b").await.unwrap();
    fs::write(w.file(&pack, "mods/a.jar"), "patched").unwrap();
    fs::remove_file(w.file(&pack, "mods/b.jar")).unwrap();
    let shared = w.store.share(&w.api, &pack.id).await.unwrap();
    assert_eq!(shared.left_out, ["A", "B"]);
}

#[tokio::test]
async fn an_empty_pack_can_be_shared() {
    let w = World::new().await;
    let pack = w.pack().await;
    let shared = w.store.share(&w.api, &pack.id).await.unwrap();
    let copy = w
        .store
        .install_shared(&w.api, &shared.code, &quiet)
        .await
        .unwrap();
    assert!(copy.files.is_empty());
}

#[tokio::test]
async fn shows_what_a_code_installs_without_installing_it() {
    let w = World::new().await;
    // Two resource packs with the same file name, and one that was taken down.
    let a = w.release(A, "a", "pack.zip").await;
    let b = w.release(B, "b", "Pack.zip").await;
    w.knows(&[&a, &b]).await;
    w.titles(&["a", "b"]).await;
    let found = w
        .api
        .read_code(&code(&[
            ("resourcepacks", A),
            ("resourcepacks", B),
            ("mods", GONE),
        ]))
        .await
        .unwrap();
    assert_eq!((found.name.as_str(), found.missing), ("Shared", 1));
    let paths: Vec<_> = found.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        ["resourcepacks/pack.zip", "resourcepacks/BBBBBBB2-Pack.zip"]
    );
    assert!(w.store.list().unwrap().packs.is_empty());
}

#[tokio::test]
async fn a_failed_install_leaves_nothing_behind() {
    let w = World::new().await;
    let mut elsewhere = w.release(A, "a", "a.jar").await;
    elsewhere["files"][0]["url"] = json!("http://evil.example/a.jar");
    let mut escaping = w.release(B, "b", "b.jar").await;
    escaping["files"][0]["filename"] = json!("../../b.jar");
    w.titles(&["a", "b"]).await;
    for version in [elsewhere, escaping] {
        let answer = Mock::given(path("/versions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!([version])))
            .mount_as_scoped(&w.server)
            .await;
        let id = version["id"].as_str().unwrap();
        let code = code(&[("mods", id)]);
        assert!(w.store.install_shared(&w.api, &code, &quiet).await.is_err());
        drop(answer);
    }
    assert!(w.store.list().unwrap().packs.is_empty());
    w.assert_tidy();
}

#[tokio::test]
async fn leaves_out_what_is_switched_off() {
    let w = World::new().await;
    let a = w.release(A, "a", "a.jar").await;
    let b = w.release(B, "b", "b.zip").await;
    w.knows(&[&a, &b]).await;
    w.titles(&["a", "b"]).await;
    let pack = w.pack().await;
    w.add(&pack, "a").await.unwrap();
    fs::create_dir_all(w.file(&pack, "resourcepacks")).unwrap();
    fs::write(w.file(&pack, "resourcepacks/b.zip"), "jar of b").unwrap();
    let off = ["mods/a.jar".to_owned()];
    w.store.switch(&pack.id, &off, false).unwrap();

    let shared = w.store.share(&w.api, &pack.id).await.unwrap();
    assert_eq!((shared.left_out.len(), shared.off), (0, 1));
    let copy = w.store.install_shared(&w.api, &shared.code, &quiet).await;
    let copy = copy.unwrap();
    assert_eq!(copy.files.len(), 1);
    assert_eq!(copy.files[0].path, "resourcepacks/b.zip");
}

#[tokio::test]
async fn a_shared_file_also_has_the_settings_and_the_picture() {
    let w = World::new().await;
    let a = w.release(A, "a", "a.jar").await;
    let b = w.release(B, "b", "b.jar").await;
    w.knows(&[&a, &b]).await;
    w.titles(&["a", "b"]).await;
    let pack = w.pack().await;
    w.add(&pack, "a").await.unwrap();
    w.add(&pack, "b").await.unwrap();
    let off = ["mods/b.jar".to_owned()];
    w.store.switch(&pack.id, &off, false).unwrap();
    for (at, body) in [
        ("mods/private.jar", "mine"),
        ("config/a.toml", "x = 1"),
        ("options.txt", "key_forward:w"),
        ("saves/World/level.dat", "world"),
    ] {
        let file = w.file(&pack, at);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, body).unwrap();
    }
    let folder = w.dir.path().join("packs").join(&pack.id);
    let picture = b"\xff\xd8\xffmy picture";
    fs::write(folder.join("picture.jpg"), picture).unwrap();
    fs::write(folder.join("icon.png"), b"\x89PNG\r\n\x1a\nicon").unwrap();

    let file = w.dir.path().join("My pack.packyard");
    let gone = w.store.share_file(&w.api, &pack.id, &file).await.unwrap();
    assert!(gone.is_empty());
    let preview = crate::preview(&file).unwrap();
    assert_eq!(preview.name, "My pack");
    assert_eq!(preview.mods, ["A", "private"]);
    assert_eq!(preview.size, 8);
    let mut zip = crate::archive::Archive::open(&file).unwrap();
    assert!(
        !zip.names().iter().any(|n| n == "mods/a.jar"),
        "it is small"
    );
    assert!(zip.read("config/a.toml").unwrap().is_some());

    let made = w.store.import(&w.api, &file, &quiet).await.unwrap();
    let read = |at| fs::read_to_string(w.file(&made, at)).ok();
    assert_eq!(read("mods/a.jar").as_deref(), Some("jar of a"));
    assert_eq!(read("mods/private.jar").as_deref(), Some("mine"));
    assert_eq!(read("config/a.toml").as_deref(), Some("x = 1"));
    for private in [
        "options.txt",
        "saves/World/level.dat",
        "mods/b.jar.disabled",
    ] {
        assert_eq!(read(private), None, "{private}");
    }
    assert_eq!(made.files.len(), 2);
    let new = w.dir.path().join("packs").join(&made.id);
    assert_eq!(fs::read(new.join("picture.jpg")).unwrap(), picture);
    assert!(new.join("icon.png").is_file() && new.join("settings.json").is_file());
    w.assert_tidy();
}

#[tokio::test]
async fn a_modrinth_pack_keeps_its_landscape() {
    let w = World::new().await;
    let pack = w.pack().await;
    let folder = w.dir.path().join("packs").join(&pack.id);
    fs::write(folder.join("cover.json"), r#"{"look":"village","seed":4}"#).unwrap();
    let file = w.dir.path().join("x.mrpack");
    w.store.export(&w.api, &pack.id, &file).unwrap();
    let made = w.store.import(&w.api, &file, &quiet).await.unwrap();
    assert_eq!(w.store.cover(&made.id).unwrap().unwrap().look, "village");
    assert!(!w.file(&made, "packyard").exists());
}
