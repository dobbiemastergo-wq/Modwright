use std::collections::BTreeMap;

use rusqlite::Connection;
use walkdir::WalkDir;

use super::*;
use crate::{AppPack, ModrinthApp};

/// Copied from the database of Modrinth App 0.25.1, without the columns that
/// don't matter here.
const NEW: &str = "
    CREATE TABLE settings (id INTEGER NOT NULL CHECK (id = 0), custom_dir TEXT NULL);
    CREATE TABLE instances (
        id TEXT NOT NULL, path TEXT NOT NULL, applied_content_set_id TEXT NULL,
        name TEXT NOT NULL, last_played INTEGER NULL, PRIMARY KEY (id), UNIQUE (path));
    CREATE TABLE instance_content_sets (
        id TEXT NOT NULL, instance_id TEXT NOT NULL, game_version TEXT NOT NULL,
        loader TEXT NOT NULL, loader_version TEXT NULL, PRIMARY KEY (id));";
/// The older layout.
const OLD: &str = "
    CREATE TABLE settings (id INTEGER NOT NULL CHECK (id = 0), custom_dir TEXT NULL);
    CREATE TABLE profiles (
        path TEXT NOT NULL PRIMARY KEY, name TEXT NOT NULL, game_version TEXT NOT NULL,
        mod_loader TEXT NOT NULL, mod_loader_version TEXT NULL, last_played INTEGER NULL);
    INSERT INTO settings VALUES (0, NULL);
    INSERT INTO profiles VALUES ('Old one', 'Old', '1.20.1', 'forge', '47.4.0', NULL);";

struct App {
    folder: PathBuf,
    db: Connection,
}

impl App {
    fn new(w: &World, schema: &str) -> Self {
        let folder = w.dir.path().join("Modrinth 100% App #1");
        fs::create_dir(&folder).unwrap();
        let db = Connection::open(folder.join("app.db")).unwrap();
        db.pragma_update(None, "journal_mode", "wal").unwrap();
        db.execute_batch(schema).unwrap();
        Self { folder, db }
    }

    fn add(&self, folder: &str, loader: &str, version: Option<&str>, played: Option<i64>) {
        let set = format!("{folder} set");
        self.db
            .execute(
                "INSERT INTO instances VALUES (?1, ?1, ?2, 'Name of ' || ?1, ?3)",
                (folder, &set, played),
            )
            .unwrap();
        self.db
            .execute(
                "INSERT INTO instance_content_sets VALUES (?1, ?2, '1.21.1', ?3, ?4)",
                (&set, folder, loader, version),
            )
            .unwrap();
        self.write(folder, "options.txt", "fov:1");
    }

    fn write(&self, folder: &str, at: &str, body: &str) -> PathBuf {
        let file = self.folder.join("profiles").join(folder).join(at);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, body).unwrap();
        file
    }

    fn contents(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let files = WalkDir::new(&self.folder).into_iter().map(|e| e.unwrap());
        files
            .filter(|e| e.file_type().is_file())
            // Only an index of the -wal file, which SQLite keeps for its readers.
            .filter(|e| e.file_name() != "app.db-shm")
            .map(|e| (e.path().to_owned(), fs::read(e.path()).unwrap()))
            .collect()
    }
}

#[tokio::test]
async fn lists_packs_while_the_app_is_open_and_after() {
    let w = World::new().await;
    assert!(ModrinthApp::at(w.dir.path()).packs().unwrap().is_empty());

    let app = App::new(&w, NEW);
    app.add("a", "fabric", Some("0.16.14"), Some(1));
    app.add("b", "vanilla", None, Some(3));
    app.add("odd", "babric", None, Some(2));
    app.add("gone", "fabric", Some("0.16.14"), None);
    fs::remove_dir_all(app.folder.join("profiles/gone")).unwrap();
    let pack = |folder: &str, loader, version: Option<&str>| AppPack {
        folder: folder.into(),
        name: format!("Name of {folder}"),
        minecraft: "1.21.1".into(),
        loader,
        loader_version: version.map(String::from),
    };
    let expected = [
        pack("b", Some(Loader::Vanilla), None),
        pack("odd", None, None),
        pack("a", Some(Loader::Fabric), Some("0.16.14")),
    ];
    let reader = ModrinthApp::at(&app.folder);
    let before = app.contents();
    assert_eq!(reader.packs().unwrap(), expected);
    assert_eq!(app.contents(), before);

    let App { folder, db } = app;
    db.close().unwrap();
    assert_eq!(reader.packs().unwrap(), expected);
    let left = fs::read_dir(folder).unwrap().count();
    assert_eq!(left, 2, "only app.db and profiles, nothing new");
}

#[tokio::test]
async fn reads_the_older_app_and_a_moved_folder() {
    let w = World::new().await;
    let app = App::new(&w, OLD);
    let elsewhere = w.dir.path().join("elsewhere");
    fs::create_dir_all(elsewhere.join("profiles/Old one")).unwrap();
    let reader = ModrinthApp::at(&app.folder);
    assert!(reader.packs().unwrap().is_empty());
    app.db
        .execute("UPDATE settings SET custom_dir = ?1", [elsewhere.to_str()])
        .unwrap();
    let packs = reader.packs().unwrap();
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0].loader, Some(Loader::Forge));
}

#[tokio::test]
async fn brings_a_pack_over_with_its_worlds() {
    let w = World::new().await;
    let app = App::new(&w, NEW);
    app.add("p", "fabric", None, None);
    let jar = app.write("p", "mods/a.jar", "jar of a");
    let mut locked = fs::metadata(&jar).unwrap().permissions();
    locked.set_readonly(true);
    fs::set_permissions(&jar, locked).unwrap();
    for (at, body) in [
        ("mods/own.jar", "home made"),
        ("mods/off.jar.disabled", "jar of c"),
        ("saves/World/level.dat", "world"),
        ("logs/latest.log", "log"),
        ("config/logs/keep.txt", "keep"),
    ] {
        app.write("p", at, body);
    }
    let version = w.version("a", json!([needs("b")]));
    let hash = version["files"][0]["hashes"]["sha512"].as_str().unwrap();
    let off = w.version("c", json!([]));
    let off_hash = off["files"][0]["hashes"]["sha512"].as_str().unwrap();
    Mock::given(method("POST"))
        .and(path("/version_files"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ hash: version, off_hash: off })),
        )
        .mount(&w.server)
        .await;
    w.titles(&["a", "c"]).await;

    let before = app.contents();
    let last = AtomicUsize::new(0);
    let count = |done, total| {
        assert_eq!(total, 6);
        last.store(done, Ordering::Relaxed);
    };
    let pack = w
        .store
        .bring_over(&w.api, &ModrinthApp::at(&app.folder), "p", &count)
        .await
        .unwrap();

    assert_eq!(app.contents(), before, "the Modrinth App is left alone");
    assert_eq!(last.into_inner(), 6);
    assert_eq!(w.store.get(&pack.id).unwrap(), pack);
    assert_eq!(pack.name, "Name of p");
    assert_eq!(pack.loader_version, "0.16.14");
    assert_eq!(pack.files.len(), 2);
    assert_eq!((pack.files[0].title.as_str(), pack.files[0].size), ("A", 8));
    assert_eq!(pack.files[1].title, "C");
    assert!(
        !pack.files[1].is_on(),
        "it stays off, and can be switched on"
    );
    let read = |at| fs::read_to_string(w.file(&pack, at)).ok();
    for (at, body) in [
        ("mods/own.jar", Some("home made")),
        ("mods/off.jar.disabled", Some("jar of c")),
        ("saves/World/level.dat", Some("world")),
        ("options.txt", Some("fov:1")),
        ("config/logs/keep.txt", Some("keep")),
        ("logs/latest.log", None),
    ] {
        assert_eq!(read(at).as_deref(), body, "{at}");
    }
    let copied = fs::metadata(w.file(&pack, "mods/a.jar")).unwrap();
    assert!(!copied.permissions().readonly());
    w.assert_tidy();
}

#[tokio::test]
async fn explains_what_it_cannot_bring_over() {
    let w = World::new().await;
    let app = App::new(&w, NEW);
    app.add("odd", "babric", None, None);
    let reader = ModrinthApp::at(&app.folder);
    for (folder, says) in [("odd", "a mod loader"), ("../..", "no longer in")] {
        let result = w.store.bring_over(&w.api, &reader, folder, &quiet).await;
        let error = result.unwrap_err().to_string();
        assert!(error.contains(says), "{error}");
    }
    w.assert_tidy();
}
