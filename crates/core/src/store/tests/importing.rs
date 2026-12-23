use std::time::{Duration, SystemTime};

use super::*;

/// A mod file as Fabric mods are.
fn jar(id: &str, name: &str, minecraft: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("fabric.mod.json", options).unwrap();
    let info = json!({
        "id": id, "name": name, "version": "3.1", "depends": { "minecraft": minecraft },
    });
    zip.write_all(info.to_string().as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}

fn manifest(files: Value) -> Vec<u8> {
    json!({
        "minecraft": {
            "version": "1.21.1",
            "modLoaders": [{ "id": "fabric-0.16.14", "primary": true }],
        },
        "manifestType": "minecraftModpack", "manifestVersion": 1,
        "name": "From CurseForge", "version": "7", "author": "me",
        "files": files, "overrides": "overrides",
    })
    .to_string()
    .into_bytes()
}

fn link(slug: &str, text: &str) -> String {
    format!(r#"<li><a href="https://www.curseforge.com/minecraft/mc-mods/{slug}">{text}</a></li>"#)
}

fn titles(pack: &Pack) -> Vec<&str> {
    pack.files.iter().map(|f| f.title.as_str()).collect()
}

impl World {
    /// Tells what Modrinth knows about these projects, each with its licence.
    async fn projects(&self, all: &[(&str, &str)]) {
        let all: Vec<Value> = all
            .iter()
            .map(|(id, licence)| {
                json!({
                    "id": id, "slug": id, "title": id.to_uppercase(), "icon_url": null,
                    "project_type": "mod", "license": { "id": licence },
                })
            })
            .collect();
        self.get("/projects", json!(all)).await;
    }

    /// Makes Modrinth recognise the files of these mods.
    async fn recognises(&self, projects: &[&str]) {
        let mut known = serde_json::Map::new();
        for project in projects {
            let version = self.version(project, json!([]));
            let hash = version["files"][0]["hashes"]["sha512"].as_str().unwrap();
            known.insert(hash.to_owned(), version.clone());
        }
        Mock::given(method("POST"))
            .and(path("/version_files"))
            .respond_with(ResponseTemplate::new(200).set_body_json(Value::Object(known)))
            .mount(&self.server)
            .await;
    }

    async fn no_search_results(&self) {
        let nothing = json!({ "hits": [], "offset": 0, "total_hits": 0 });
        self.get("/search", nothing).await;
    }

    async fn open(&self, file: &Path) -> Result<Imported> {
        self.store.import_any(&self.api, file, &quiet).await
    }
}

#[tokio::test]
async fn imports_a_curseforge_pack_as_far_as_modrinth_has_it() {
    let w = World::new().await;
    for id in ["a", "b", "taken", "needed"] {
        w.publish(id, json!([])).await;
    }
    w.publish("needs", json!([needs("needed")])).await;
    w.projects(&[
        ("a", "MIT"),
        ("needs", "MIT"),
        ("needed", "MIT"),
        // Another mod happens to have the same address on Modrinth.
        ("taken", "MIT"),
    ])
    .await;
    // This one has another address, and is found by its name and author.
    let hit = |id: &str, author: &str| {
        json!({
            "project_id": id, "title": "Bee (Fabric)", "description": "", "author": author,
            "downloads": 1, "icon_url": null,
        })
    };
    let hits = json!([hit("wrong", "Someone else"), hit("b", "Bea")]);
    w.get(
        "/search",
        json!({ "hits": hits, "offset": 0, "total_hits": 2 }),
    )
    .await;
    let list = [
        link("a", "A (by Ann)"),
        link("bee", "Bee (by Bea)"),
        link("taken", "Not the same (by X)"),
        link("needs", "Needs"),
    ]
    .concat();
    let file = w.zip_of(
        "pack.zip",
        &[
            (
                "manifest.json",
                &manifest(json!([
                    { "projectID": 1, "fileID": 10, "required": true },
                    { "projectID": 2, "fileID": 20, "required": true },
                    { "projectID": 3, "fileID": 30, "required": true },
                    { "projectID": 4, "fileID": 40, "required": true },
                ])),
            ),
            ("modlist.html", list.as_bytes()),
            ("overrides/config/a.toml", b"x = 1"),
            ("overrides/mods/own.jar", &jar("own", "My own mod", "*")),
        ],
    );
    let Imported {
        pack,
        missing,
        note,
    } = w.open(&file).await.unwrap();

    assert_eq!(
        (pack.name.as_str(), pack.version.as_str()),
        ("From CurseForge", "7")
    );
    assert_eq!(
        (pack.loader, pack.loader_version.as_str()),
        (Loader::Fabric, "0.16.14")
    );
    assert_eq!(titles(&pack), ["My own mod", "A", "b", "NEEDS", "NEEDED"]);
    for at in [
        "mods/a.jar",
        "mods/b.jar",
        "mods/needed.jar",
        "mods/own.jar",
        "config/a.toml",
    ] {
        assert!(w.file(&pack, at).is_file(), "{at}");
    }
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].name.as_deref(), Some("Not the same"));
    assert_eq!(
        missing[0].page,
        "https://www.curseforge.com/minecraft/mc-mods/taken"
    );
    assert!(note.unwrap().contains("newest versions"));
    assert_eq!(w.store.missing(&pack.id).unwrap(), missing);
    w.assert_tidy();
}

#[tokio::test]
async fn picks_up_what_the_player_downloads() {
    let w = World::new().await;
    w.no_search_results().await;
    w.projects(&[]).await;
    let list = [
        link("jei", "Just Enough Items (JEI) (by mezz)"),
        link("other", "Other (by x)"),
    ]
    .concat();
    let file = w.zip_of(
        "pack.zip",
        &[
            ("manifest.json", &manifest(json!([]))),
            ("modlist.html", list.as_bytes()),
        ],
    );
    let Imported { pack, missing, .. } = w.open(&file).await.unwrap();
    assert_eq!(missing.len(), 2);

    let downloads = w.dir.path().join("Downloads");
    fs::create_dir(&downloads).unwrap();
    let start = SystemTime::now() - Duration::from_secs(5);
    let look = |since| {
        w.store
            .collect_downloads(&w.api, &pack.id, &downloads, since, &missing[0].page)
    };
    fs::write(
        downloads.join("jei.jar"),
        jar("jei", "Just Enough Items", "*"),
    )
    .unwrap();
    fs::write(downloads.join("stranger.jar"), jar("s", "Stranger", "*")).unwrap();
    fs::write(downloads.join("other.jar.part"), jar("o", "Other", "*")).unwrap();
    fs::write(downloads.join("other.jar"), b"").unwrap();

    let later = SystemTime::now() + Duration::from_secs(60);
    assert!(look(later).await.unwrap().added.is_empty(), "too old");
    let now = look(start).await.unwrap();
    assert_eq!(now.added, ["Just Enough Items (JEI)"]);
    assert_eq!(titles(&now.pack), ["Just Enough Items"]);
    assert_eq!(now.missing, missing[1..]);
    assert!(w.file(&pack, "mods/jei.jar").is_file());
    assert!(!w.file(&pack, "mods/stranger.jar").exists());
    assert!(downloads.join("jei.jar").is_file(), "the download stays");
    assert!(look(start).await.unwrap().added.is_empty());

    // The player can also point at a file, and then its name doesn't matter.
    let (w, pack, page) = (&w, &pack, &missing[1].page);
    let add = |name: &str| {
        let file = downloads.join(name);
        async move { w.store.add_download(&w.api, &pack.id, page, &file).await }
    };
    assert!(add("other.jar").await.is_err(), "not a real mod");
    assert!(add("stranger.jar").await.unwrap().missing.is_empty());
    assert!(w.store.missing(&pack.id).unwrap().is_empty());
    assert_eq!(w.store.get(&pack.id).unwrap().files.len(), 2);
}

#[tokio::test]
async fn lists_mods_that_a_curseforge_pack_does_not_name() {
    let w = World::new().await;
    w.projects(&[]).await;
    let files = json!([{ "projectID": 238222, "fileID": 5, "required": true }]);
    let file = w.zip_of("pack.zip", &[("Folder/manifest.json", &manifest(files))]);
    let Imported { pack, missing, .. } = w.open(&file).await.unwrap();
    assert_eq!(
        missing[0].page,
        "https://www.curseforge.com/projects/238222"
    );
    assert_eq!(missing[0].name, None);
    let left = w.store.skip_missing(&pack.id, &missing[0].page).unwrap();
    assert!(left.is_empty());
}

#[tokio::test]
async fn exports_to_curseforge_only_what_may_be_shared() {
    let w = World::new().await;
    for id in ["free", "closed"] {
        w.publish(id, json!([])).await;
    }
    w.projects(&[
        ("free", "MIT"),
        ("closed", "LicenseRef-All-Rights-Reserved"),
    ])
    .await;
    w.recognises(&["free", "closed"]).await;
    let pack = w.pack().await;
    for id in ["free", "closed"] {
        w.add(&pack, id).await.unwrap();
    }
    for (at, body) in [
        ("mods/mine.jar", "mine"),
        ("mods/old.jar.disabled", "old"),
        ("config/a.toml", "x = 1"),
        ("saves/World/level.dat", "private"),
    ] {
        fs::create_dir_all(w.file(&pack, at).parent().unwrap()).unwrap();
        fs::write(w.file(&pack, at), body).unwrap();
    }
    let missing = json!([{
        "name": "Only there", "page": "https://www.curseforge.com/projects/7",
        "folder": "mods", "project": 7, "file": 70,
    }]);
    let folder = w.dir.path().join("packs").join(&pack.id);
    fs::write(folder.join("missing.json"), missing.to_string()).unwrap();

    let out = w.dir.path().join("out.zip");
    let left_out = w.store.export_curseforge(&w.api, &pack.id, &out).await;
    assert_eq!(left_out.unwrap(), ["CLOSED", "mods/mine.jar"]);

    let mut zip = zip::ZipArchive::new(fs::File::open(&out).unwrap()).unwrap();
    let mut names: Vec<String> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "manifest.json",
            "modlist.html",
            "overrides/config/a.toml",
            "overrides/mods/free.jar"
        ]
    );
    let info: Value = serde_json::from_reader(zip.by_name("manifest.json").unwrap()).unwrap();
    assert_eq!(info["minecraft"]["modLoaders"][0]["id"], "fabric-0.16.14");
    assert_eq!(
        info["files"],
        json!([{ "projectID": 7, "fileID": 70, "required": true }])
    );
    drop(zip);

    // Packyard itself gets back what couldn't be put in.
    let Imported { pack, missing, .. } = w.open(&out).await.unwrap();
    assert_eq!(titles(&pack), ["FREE", "CLOSED"]);
    assert_eq!((missing[0].project, missing[0].file), (Some(7), Some(70)));
}

#[tokio::test]
async fn imports_prism_and_multimc_packs() {
    let w = World::new().await;
    w.projects(&[("a", "MIT")]).await;
    w.recognises(&["a"]).await;
    let info = json!({ "formatVersion": 1, "components": [
        { "uid": "org.lwjgl3", "version": "3.3.3" },
        { "uid": "net.minecraft", "version": "1.21.1" },
        { "uid": "net.fabricmc.fabric-loader", "version": "0.16.10" },
    ]});
    let info = info.to_string();
    for (root, game) in [("", ".minecraft"), ("My instance/", "minecraft")] {
        let at = |name: &str| format!("{root}{name}");
        let inside = |name: &str| format!("{root}{game}/{name}");
        let file = w.zip_of(
            "Prism pack.zip",
            &[
                (&at("mmc-pack.json"), info.as_bytes()),
                (&at("instance.cfg"), b"[General]\nname=My instance\n"),
                (&inside("mods/a.jar"), b"jar of a"),
                (&inside("mods/.index/a.pw.toml"), b"notes"),
                (&inside("saves/World/level.dat"), b"world"),
                (&inside("logs/latest.log"), b"log"),
            ],
        );
        let pack = w.open(&file).await.unwrap().pack;
        assert_eq!(pack.name, "My instance");
        assert_eq!(pack.loader_version, "0.16.10");
        assert_eq!(titles(&pack), ["A"]);
        assert!(w.file(&pack, "saves/World/level.dat").is_file());
        assert!(!w.file(&pack, "logs").exists());
        assert!(!w.file(&pack, "mods/.index").exists());
    }
}

#[tokio::test]
async fn works_out_what_a_plain_zip_is_for() {
    let w = World::new().await;
    w.projects(&[("a", "MIT")]).await;
    w.recognises(&["a"]).await;
    let release = |v: &str| json!({ "version": v, "version_type": "release" });
    let versions = json!([release("1.21.2"), release("1.21.1"), release("1.20.1")]);
    w.get("/tag/game_version", versions).await;

    // One mod is on Modrinth, for 1.21.1 only. The other says it itself.
    let other = jar("own", "Own", ">=1.21");
    let file = w.zip_of("Mods.zip", &[("a.jar", b"jar of a"), ("own.jar", &other)]);
    let pack = w.open(&file).await.unwrap().pack;
    assert_eq!(pack.name, "Mods");
    assert_eq!(
        (pack.minecraft.as_str(), pack.loader),
        ("1.21.1", Loader::Fabric)
    );
    assert_eq!(pack.loader_version, "0.16.14");
    assert_eq!(titles(&pack), ["A", "Own"]);

    let file = w.zip_of(
        "Whole.zip",
        &[
            (".minecraft/mods/a.jar", b"jar of a"),
            (".minecraft/options.txt", b"mine"),
            (".minecraft/launcher_accounts.json", b"secret"),
        ],
    );
    let pack = w.open(&file).await.unwrap().pack;
    assert!(w.file(&pack, "options.txt").is_file());
    assert!(!w.file(&pack, "launcher_accounts.json").exists());

    for (files, says) in [
        (("readme.txt", &b"hi"[..]), "no modpack"),
        (("mods/what.jar", &b"?"[..]), "can't tell"),
    ] {
        let error = w.open(&w.zip_of("bad.zip", &[files])).await.unwrap_err();
        assert!(error.to_string().contains(says), "{error}");
    }
    w.assert_tidy();
}

#[tokio::test]
async fn refuses_files_outside_the_pack_in_every_format() {
    let w = World::new().await;
    w.projects(&[]).await;
    let info = json!({ "components": [
        { "uid": "net.minecraft", "version": "1.21.1" },
        { "uid": "net.fabricmc.fabric-loader", "version": "0.16.10" },
    ]})
    .to_string();
    let manifest = manifest(json!([]));
    let cases: [&[(&str, &[u8])]; 4] = [
        &[
            ("manifest.json", &manifest),
            ("overrides/../../evil.txt", b"x"),
        ],
        &[
            ("manifest.json", &manifest),
            ("overrides\\..\\..\\evil.txt", b"x"),
        ],
        &[
            ("mmc-pack.json", info.as_bytes()),
            (".minecraft/../../../evil.txt", b"x"),
        ],
        &[("mods/a.jar", b"a"), ("../../evil.txt", b"x")],
    ];
    for files in cases {
        assert!(
            w.open(&w.zip_of("bad.zip", files)).await.is_err(),
            "{files:?}"
        );
        assert!(w.store.list().unwrap().packs.is_empty());
        w.assert_tidy();
    }
    assert!(!w.dir.path().join("evil.txt").exists());
}

/// Talks to the real services. Run with `cargo test -- --ignored live`.
#[tokio::test]
#[ignore = "needs the internet"]
async fn live_import_and_export_curseforge_packs() {
    let dir = TempDir::new().unwrap();
    let api = Api::new(Endpoints::default()).unwrap();
    let store = Store::open(dir.path().join("packs")).unwrap();
    let list = [
        link("sodium", "Sodium (by jellysquid3)"),
        link("fabric-api", "Fabric API (by modmuss50)"),
        link(
            "cloth-config",
            "Cloth Config API (Fabric/Forge/NeoForge) (by shedaniel)",
        ),
        link("no-such-mod-at-all", "No such mod at all (by nobody)"),
    ]
    .concat();
    let from = dir.path().join("from.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&from).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    for (name, body) in [
        ("manifest.json", manifest(json!([]))),
        ("modlist.html", list.into_bytes()),
    ] {
        zip.start_file(name, options).unwrap();
        zip.write_all(&body).unwrap();
    }
    zip.finish().unwrap();
    let first = store.import_any(&api, &from, &quiet).await.unwrap();
    println!("Found {:?}, not {:?}", titles(&first.pack), first.missing);
    assert_eq!(first.pack.files.len(), 3);
    assert_eq!(first.missing.len(), 1);

    let to = dir.path().join("to.zip");
    let left_out = store.export_curseforge(&api, &first.pack.id, &to).await;
    println!("Couldn't be put in: {:?}", left_out.unwrap());
    let second = store.import_any(&api, &to, &quiet).await.unwrap();
    let versions = |pack: &Pack| {
        let mut all: Vec<_> = pack.files.iter().map(|f| f.version_id.clone()).collect();
        all.sort();
        all
    };
    assert_eq!(versions(&first.pack), versions(&second.pack));

    // The mods alone are enough to know what they are for.
    let mods = store.game_folder(&first.pack.id).unwrap().join("mods");
    let plain = dir.path().join("Just mods.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&plain).unwrap());
    for file in fs::read_dir(mods).unwrap() {
        let file = file.unwrap();
        let name = file.file_name().into_string().unwrap();
        zip.start_file(name, options).unwrap();
        zip.write_all(&fs::read(file.path()).unwrap()).unwrap();
    }
    zip.finish().unwrap();
    let third = store.import_any(&api, &plain, &quiet).await.unwrap().pack;
    println!("Plain zip: {} {}", third.loader.name(), third.minecraft);
    assert_eq!(third.loader, Loader::Fabric);
    assert_eq!(versions(&first.pack), versions(&third));
}

#[tokio::test]
async fn shows_what_a_pack_file_holds_without_downloading() {
    let w = World::new().await;
    let mut server_only = w.index_file("s", "mods/s.jar");
    server_only["env"] = json!({ "client": "unsupported", "server": "required" });
    let mod_file = w.index_file("a", "mods/Alpha.jar");
    let shader = w.index_file("b", "shaderpacks/b.zip");
    let size = mod_file["fileSize"].as_u64().unwrap() + shader["fileSize"].as_u64().unwrap();
    let index = w.index(json!([mod_file, shader, server_only]));
    let file = w.zip(
        &index,
        &[
            ("overrides/mods/beta.jar", "own"),
            ("overrides/config/a.toml", "x = 1"),
        ],
    );

    let preview = crate::preview(&file).unwrap();
    assert_eq!(
        (preview.name.as_str(), preview.version.as_str()),
        ("Imported", "2.3")
    );
    assert_eq!(
        (preview.minecraft.as_str(), preview.loader),
        ("1.21.1", Loader::Fabric)
    );
    assert_eq!(preview.mods, ["Alpha", "beta"]);
    assert_eq!(preview.size, size);

    let other = w.zip_of("other.mrpack", &[("notes.txt", b"hello")]);
    assert!(crate::preview(&other).is_err());
}
