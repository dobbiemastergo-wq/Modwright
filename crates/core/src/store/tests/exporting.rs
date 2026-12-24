use super::*;
use crate::{Extra, LaunchOptions};

fn write(w: &World, pack: &Pack, files: &[(&str, &str)]) {
    for (at, body) in files {
        let file = w.file(pack, at);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, body).unwrap();
    }
}

/// What a pack file puts in the game folder.
fn inside(file: &Path) -> Vec<String> {
    let mut zip = zip::ZipArchive::new(fs::File::open(file).unwrap()).unwrap();
    let mut names = Vec::new();
    for i in 0..zip.len() {
        let entry = zip.by_index(i).unwrap();
        let name = entry.name().unwrap().into_owned();
        names.extend(name.strip_prefix("overrides/").map(str::to_owned));
    }
    names.sort();
    names
}

async fn knows_nothing(w: &World) {
    Mock::given(method("POST"))
        .and(path("/version_files"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&w.server)
        .await;
    w.titles(&[]).await;
}

#[tokio::test]
async fn private_files_only_go_in_when_the_player_says_so() {
    let w = World::new().await;
    knows_nothing(&w).await;
    let pack = w.pack().await;
    write(
        &w,
        &pack,
        &[
            ("config/a.toml", "x = 1"),
            ("options.txt", "fov:1\nlastServer:play.example.com\n"),
            ("patchouli_books/guide/book.json", "{}"),
            ("saves/World/level.dat", "world"),
            ("saves/World/session.lock", "locked"),
            ("servers.dat", "servers"),
            ("journeymap/data/play.example.com/map.png", "map"),
            ("logs/latest.log", "log"),
            ("usercache.json", "[]"),
            ("launcher_accounts.json", "secret"),
        ],
    );
    fs::create_dir(w.file(&pack, "empty")).unwrap();
    let extra = |name: &str, included| Extra {
        name: name.into(),
        included,
    };
    assert_eq!(
        w.store.extras(&pack.id).unwrap(),
        [
            extra("options.txt", true),
            extra("patchouli_books", true),
            extra("journeymap", false),
            extra("saves", false),
            extra("servers.dat", false),
        ]
    );

    let out = w.dir.path().join("out.mrpack");
    w.store.export(&w.api, &pack.id, &out).unwrap();
    let usual = [
        "config/a.toml",
        "options.txt",
        "patchouli_books/guide/book.json",
    ];
    assert_eq!(inside(&out), usual);
    let copy = w.store.import(&w.api, &out, &quiet).await.unwrap();
    let options = fs::read_to_string(w.file(&copy, "options.txt")).unwrap();
    assert_eq!(options, "fov:1\n", "without the last server");

    let out = w.dir.path().join("out.zip");
    let left_out = w.store.export_curseforge(&w.api, &pack.id, &out).await;
    assert!(left_out.unwrap().is_empty());
    assert_eq!(inside(&out), usual);

    let chosen = ["saves".to_owned()];
    w.store
        .export_with(&w.api, &pack.id, Some(&chosen), &out)
        .unwrap();
    assert_eq!(inside(&out), ["config/a.toml", "saves/World/level.dat"]);

    for wrong in ["logs", "../pack.json", "launcher_accounts.json", "gone"] {
        let chosen = [wrong.to_owned()];
        let result = w.store.export_with(&w.api, &pack.id, Some(&chosen), &out);
        assert!(result.is_err(), "{wrong}");
    }
}

#[tokio::test]
async fn packs_in_extra_folders_stay_out_of_curseforge_files() {
    let w = World::new().await;
    knows_nothing(&w).await;
    let pack = w.pack().await;
    write(
        &w,
        &pack,
        &[
            ("global_packs/theirs.zip", "?"),
            ("global_packs/order.json", "[]"),
        ],
    );
    let out = w.dir.path().join("out.zip");
    let left_out = w.store.export_curseforge(&w.api, &pack.id, &out).await;
    assert_eq!(left_out.unwrap(), ["global_packs/theirs.zip"]);
    assert_eq!(inside(&out), ["global_packs/order.json"]);
}

#[tokio::test]
async fn a_pack_without_a_mod_loader_works_everywhere() {
    let w = World::new().await;
    knows_nothing(&w).await;
    let made = w.store.create(&w.api, "Plain", "1.21.1", Loader::Vanilla);
    let pack = made.await.unwrap();
    write(&w, &pack, &[("options.txt", "fov:1")]);
    let is_same = |copy: &Pack| {
        assert_eq!(
            (copy.minecraft.as_str(), copy.loader),
            ("1.21.1", Loader::Vanilla)
        );
        assert_eq!(copy.loader_version, "");
        assert_eq!(w.store.get(&copy.id).unwrap(), *copy);
    };
    is_same(&pack);

    let out = w.dir.path().join("out.mrpack");
    w.store.export(&w.api, &pack.id, &out).unwrap();
    is_same(&w.store.import(&w.api, &out, &quiet).await.unwrap());
    w.store
        .export_curseforge(&w.api, &pack.id, &out)
        .await
        .unwrap();
    is_same(&w.store.import(&w.api, &out, &quiet).await.unwrap());
    let shared = w.store.share(&w.api, &pack.id).await.unwrap();
    let copy = w.store.install_shared(&w.api, &shared.code, &quiet).await;
    is_same(&copy.unwrap());
    let prism = json!({ "components": [
        { "uid": "org.lwjgl3", "version": "3.3.3" },
        { "uid": "net.minecraft", "version": "1.21.1" },
    ]});
    let file = w.zip_of("p.zip", &[("mmc-pack.json", prism.to_string().as_bytes())]);
    is_same(&w.store.import(&w.api, &file, &quiet).await.unwrap());

    let report = w.store.check_updates(&w.api, &pack.id, &quiet).await;
    assert!(report.unwrap().updates.is_empty());

    let folder = w.dir.path().join(".minecraft");
    fs::create_dir(&folder).unwrap();
    let list = folder.join("launcher_profiles.json");
    fs::write(&list, r#"{"profiles":{}}"#).unwrap();
    let game = w.store.game_folder(&pack.id).unwrap();
    let launcher = Launcher::at(folder, true);
    launcher
        .add(&w.api, &pack, &game, &LaunchOptions::default())
        .await
        .unwrap();
    let list: Value = serde_json::from_slice(&fs::read(list).unwrap()).unwrap();
    let entry = &list["profiles"][format!("modwright-{}", pack.id)];
    assert_eq!(entry["lastVersionId"], "1.21.1");
}

#[tokio::test]
async fn a_pack_with_an_unknown_loader_is_refused() {
    let w = World::new().await;
    let mut index = w.index(json!([]));
    index["dependencies"] = json!({ "minecraft": "1.21.1", "liteloader": "1" });
    let file = w.zip(&index, &[]);
    let error = w.store.import(&w.api, &file, &quiet).await.unwrap_err();
    assert!(error.to_string().contains("mod loader"), "{error}");
}

#[tokio::test]
async fn only_offers_loaders_that_exist() {
    let w = World::new().await;
    // What Fabric's server answers for a version it doesn't have.
    Mock::given(path("/versions/loader/1.8.9"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!([])))
        .mount(&w.server)
        .await;
    w.get(
        "/versions/releases/net/neoforged/neoforge",
        json!({ "versions": ["21.1.77"] }),
    )
    .await;
    w.get(
        "/forge/promotions_slim.json",
        json!({ "promos": { "1.8.9-latest": "11.15.1.2318" } }),
    )
    .await;
    assert_eq!(w.api.available_loaders("1.8.9").await, [Loader::Forge]);
    assert_eq!(
        w.api.available_loaders("1.21.1").await,
        [Loader::Fabric, Loader::NeoForge]
    );
}

#[tokio::test]
async fn still_offers_a_loader_whose_server_is_down() {
    let w = World::new().await;
    w.get("/forge/promotions_slim.json", json!({ "promos": {} }))
        .await;
    Mock::given(path("/versions/releases/net/neoforged/neoforge"))
        .respond_with(ResponseTemplate::new(400))
        .mount(&w.server)
        .await;
    assert_eq!(
        w.api.available_loaders("1.21.1").await,
        [Loader::Fabric, Loader::NeoForge]
    );
    // It was never made for these.
    for minecraft in ["1.12.2", "1.20"] {
        let found = w.api.available_loaders(minecraft).await;
        assert!(!found.contains(&Loader::NeoForge), "{minecraft}");
    }
}

#[tokio::test]
#[ignore = "needs the internet"]
async fn live_available_loaders() {
    let api = Api::new(Endpoints::default()).unwrap();
    for (minecraft, expected) in [
        ("1.21.1", Loader::ALL.to_vec()),
        ("1.12.2", vec![Loader::Forge]),
        ("1.0", vec![]),
    ] {
        let found = api.available_loaders(minecraft).await;
        assert_eq!(found, expected, "{minecraft}");
    }
}
