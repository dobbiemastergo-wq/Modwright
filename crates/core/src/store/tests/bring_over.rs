use std::collections::BTreeMap;

use rusqlite::Connection;
use walkdir::WalkDir;

use super::*;
use crate::{App as KeptIn, AppPack, ModrinthApp, OtherApps};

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

    fn pack(&self, folder: &str) -> AppPack {
        let mut all = ModrinthApp::at(&self.folder).packs().unwrap().into_iter();
        all.find(|p| p.folder == folder).unwrap()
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
    let games = app.folder.join("profiles");
    let pack = |folder: &str, loader, version: Option<&str>| AppPack {
        app: KeptIn::Modrinth,
        game: games.join(folder),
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
        .bring_over(&w.api, app.pack("p"), &count)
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
    let result = w.store.bring_over(&w.api, app.pack("odd"), &quiet).await;
    let error = result.unwrap_err().to_string();
    assert!(error.contains("a mod loader"), "{error}");
    w.assert_tidy();
}

/// Writes these files in the player's folder and says what to look for there.
fn pc(w: &World, files: &[(&str, &str)]) -> OtherApps {
    for (at, body) in files {
        let file = w.dir.path().join(at);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, body).unwrap();
    }
    OtherApps {
        home: w.dir.path().join("home"),
        documents: Some(w.dir.path().join("documents")),
        data: w.dir.path().join("data"),
    }
}

#[tokio::test]
async fn finds_packs_in_every_launcher() {
    let w = World::new().await;
    let moved = w.dir.path().join("Other drive");
    let inner = json!({ "minecraftRoot": moved.join("cf") }).to_string();
    let storage = json!({ "minecraft-settings": inner }).to_string();
    let prism = format!("[General]\nInstanceDir={}\n", {
        let path = moved.join("prism").to_string_lossy().into_owned();
        path.replace('\\', r"\\")
    });
    let gd = moved.join("gd").to_string_lossy().into_owned();
    let part = |uid: &str, version: &str| json!({ "uid": uid, "version": version });
    let components = json!({ "components": [
        part("net.minecraft", "1.20.1"),
        part("org.quiltmc.quilt-loader", "0.23.0"),
    ] });
    let apps = pc(
        &w,
        &[
            // One in the usual place, and one in the place that was chosen.
            (
                "home/curseforge/minecraft/Instances/One/minecraftinstance.json",
                r#"{"name":"Forged","gameVersion":"1.20.1","baseModLoader":{"name":"forge-47.2.0"}}"#,
            ),
            ("data/CurseForge/storage.json", &storage),
            (
                "Other drive/cf/Instances/Two/minecraftinstance.json",
                r#"{"name":"Woven","gameVersion":"1.21.1","baseModLoader":{"name":"fabric-0.16.14-1.21.1"}}"#,
            ),
            (
                "Other drive/cf/Instances/Three/minecraftinstance.json",
                r#"{"name":"Plain","gameVersion":"1.21.1","baseModLoader":null}"#,
            ),
            (
                "Other drive/cf/Instances/Broken/minecraftinstance.json",
                "{",
            ),
            ("data/PrismLauncher/prismlauncher.cfg", &prism),
            ("Other drive/prism/q/mmc-pack.json", &components.to_string()),
            (
                "Other drive/prism/q/instance.cfg",
                "[General]\nname=Quilted\n",
            ),
            ("Other drive/prism/q/minecraft/options.txt", ""),
            // Never played, so it has no game folder.
            (
                "Other drive/prism/new/mmc-pack.json",
                &components.to_string(),
            ),
            (
                "data/ATLauncher/instances/AT/instance.json",
                r#"{"id":"1.20.1","launcher":{"name":"From AT","loaderVersion":{"type":"NeoForge","version":"1.20.1-47.1.79"}}}"#,
            ),
            ("data/gdlauncher_carbon/runtime_path_override", &gd),
            (
                "Other drive/gd/instances/g/instance.json",
                r#"{"_version":"1","name":"From GD","game_configuration":{"version":{"release":"1.21.1","modloaders":[{"type":"Neoforge","version":"21.1.77"}]}}}"#,
            ),
            ("Other drive/gd/instances/g/instance/options.txt", ""),
            (
                "data/gdlauncher_next/instances/Older/config.json",
                r#"{"loader":{"loaderType":"liteloader","mcVersion":"1.12.2"}}"#,
            ),
        ],
    );
    let found = apps.packs().unwrap();
    let mut found: Vec<_> = found
        .iter()
        .map(|p| {
            let loader = p.loader.map(Loader::name).unwrap_or("?");
            let version = p.loader_version.as_deref().unwrap_or_default();
            format!("{:?} {} {} {loader} {version}", p.app, p.name, p.minecraft)
        })
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            "AtLauncher From AT 1.20.1 NeoForge 47.1.79",
            "CurseForge Forged 1.20.1 Forge 47.2.0",
            "CurseForge Plain 1.21.1 Vanilla ",
            "CurseForge Woven 1.21.1 Fabric 0.16.14",
            "GdLauncher From GD 1.21.1 NeoForge 21.1.77",
            "GdLauncher Older 1.12.2 ? ",
            "Prism Quilted 1.20.1 Quilt 0.23.0",
        ]
    );
    assert!(apps.pack(KeptIn::CurseForge, "../One").is_err());
}

#[tokio::test]
async fn leaves_the_files_of_the_launcher_itself() {
    let w = World::new().await;
    Mock::given(path("/version_files"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&w.server)
        .await;
    let folder = "home/curseforge/minecraft/Instances/One";
    let at = |file: &str| format!("{folder}/{file}");
    let apps = pc(
        &w,
        &[
            (
                &at("minecraftinstance.json"),
                r#"{"gameVersion":"1.21.1","baseModLoader":{"name":"fabric-0.16.14-1.21.1"}}"#,
            ),
            (&at("manifest.json"), "{}"),
            (&at("mods/own.jar"), "mine"),
            (&at("config/manifest.json"), "a mod's own"),
            (&at("saves/World/level.dat"), "world"),
        ],
    );
    let found = apps.pack(KeptIn::CurseForge, "One").unwrap();
    let pack = w.store.bring_over(&w.api, found, &quiet).await.unwrap();
    assert_eq!((pack.name.as_str(), pack.loader), ("One", Loader::Fabric));
    let has = |at| w.file(&pack, at).is_file();
    assert!(has("mods/own.jar") && has("config/manifest.json") && has("saves/World/level.dat"));
    assert!(!has("minecraftinstance.json") && !has("manifest.json"));
    assert!(w.dir.path().join(at("manifest.json")).is_file());
    w.assert_tidy();
}
