use super::*;
use crate::{Found, InstallLink, MakerKind, PageKind, Source};

fn project(id: &str, kind: &str) -> Value {
    json!({ "id": id, "title": id.to_uppercase(), "icon_url": null, "project_type": kind })
}

#[tokio::test]
async fn lists_the_versions_of_a_modpack_and_what_is_in_one() {
    let w = World::new().await;
    let version = |id: &str, day: u8, file: &str| {
        json!({
            "id": id, "project_id": "modpack", "version_number": id, "version_type": "release",
            "date_published": format!("2026-01-{day:02}T00:00:00Z"), "changelog": " ",
            "game_versions": ["1.21.1"], "loaders": ["fabric"],
            "dependencies": [
                { "project_id": "b", "version_id": "b-v1", "dependency_type": "embedded" },
                { "project_id": "a", "version_id": null, "dependency_type": "embedded" },
                { "project_id": "a", "version_id": null, "dependency_type": "embedded" },
                { "project_id": "other", "version_id": null, "dependency_type": "optional" },
                { "project_id": null, "version_id": null, "file_name": "own.jar",
                  "dependency_type": "embedded" },
            ],
            "files": [{ "url": "", "filename": file, "primary": true, "size": 1,
                        "hashes": { "sha1": "", "sha512": "" } }],
        })
    };
    w.get(
        "/project/modpack/version",
        json!([
            version("old", 1, "old.mrpack"),
            version("new", 2, "new.mrpack"),
            version("notes", 3, "readme.txt"),
        ]),
    )
    .await;
    w.get("/version/new", version("new", 2, "new.mrpack")).await;
    Mock::given(path("/projects"))
        .and(query_param("ids", r#"["b","a"]"#))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!([project("b", "mod"), project("a", "datapack")])),
        )
        .mount(&w.server)
        .await;

    let versions = w.api.modpack_versions("modpack").await.unwrap();
    let ids: Vec<&str> = versions.iter().map(|v| v.id.as_str()).collect();
    assert_eq!(ids, ["new", "old"]);
    assert_eq!(versions[0].changelog, None);

    let contents = w.api.modpack_contents("new").await.unwrap();
    let items: Vec<_> = contents
        .items
        .iter()
        .map(|i| (i.title.as_str(), i.kind))
        .collect();
    assert_eq!(items, [("A", None), ("B", Some(PageKind::Mod))]);
    assert_eq!(contents.elsewhere, ["own.jar"]);
}

#[tokio::test]
async fn follows_links_to_install_something() {
    let w = World::new().await;
    w.publish("pack", json!([])).await;
    w.get("/projects", json!([project("pack", "modpack")]))
        .await;
    let expected = |version: Option<&str>| {
        Some(Found {
            project: "pack".into(),
            kind: PageKind::Modpack,
            title: "PACK".into(),
            icon_url: None,
            version: version.map(String::from),
        })
    };
    let follow = async |link: &str| {
        let link = InstallLink::read(link).unwrap();
        w.api.follow_install_link(&link).await.unwrap()
    };
    assert_eq!(follow("modrinth://modpack/pack").await, expected(None));
    assert_eq!(
        follow("modrinth://version/pack-v1").await,
        expected(Some("pack-v1"))
    );
    assert_eq!(follow("modrinth://version/gone").await, None);
}

#[tokio::test]
async fn shows_what_a_maker_made() {
    let w = World::new().await;
    let made = |id: &str, types: Value, downloads: u64| {
        json!({
            "id": id, "name": id, "summary": "", "project_types": types,
            "icon_url": null, "downloads": downloads,
        })
    };
    w.get(
        "/v3/user/someone",
        json!({ "id": "u1", "username": "Someone", "bio": null, "avatar_url": "a.png" }),
    )
    .await;
    w.get(
        "/v3/user/someone/projects",
        json!([
            made("small", json!(["mod"]), 1),
            made("large", json!(["plugin", "modpack"]), 9),
            made("server", json!(["plugin"]), 5),
        ]),
    )
    .await;
    let maker = w.api.maker(MakerKind::User, "someone").await.unwrap();
    assert_eq!((maker.name.as_str(), maker.about.as_str()), ("Someone", ""));
    let kinds: Vec<_> = maker.projects.iter().map(|p| p.kind).collect();
    assert_eq!(kinds, [PageKind::Modpack, PageKind::Mod]);
    assert_eq!(maker.others, 1);
    assert!(w.api.maker(MakerKind::User, "a/b").await.is_err());
}

#[tokio::test]
async fn gives_a_modpack_its_own_picture_once() {
    let w = World::new().await;
    let mut pack = w.pack().await;
    assert_eq!(w.store.own_picture(&w.api, &pack.id).await.unwrap(), None);

    // One that came from Modrinth.
    let folder = w.dir.path().join("packs").join(&pack.id);
    fs::remove_file(folder.join("own-picture")).unwrap();
    pack.origin = Some(Origin {
        source: Source::Modrinth {
            project: "modpack".into(),
            version: "v".into(),
        },
        record: String::new(),
    });
    write_pack(&folder, &pack).unwrap();
    let at = |name: &str| format!("{}/{name}", w.server.uri());
    w.get(
        "/project/modpack",
        json!({
            "icon_url": at("small.png"), "raw_icon_url": at("icon.png"),
            "gallery": [
                { "url": at("other.png"), "featured": false },
                { "url": at("nice.png"), "raw_url": "https://elsewhere.example/a.png",
                  "featured": true },
            ],
        }),
    )
    .await;
    // Without a connection it is tried again another time.
    let icon = Mock::given(path("/icon.png")).respond_with(ResponseTemplate::new(403));
    let refused = icon.mount_as_scoped(&w.server).await;
    assert!(w.store.own_picture(&w.api, &pack.id).await.is_err());
    drop(refused);
    for name in ["/icon.png", "/nice.png"] {
        Mock::given(path(name))
            .respond_with(ResponseTemplate::new(200).set_body_string(name))
            .mount(&w.server)
            .await;
    }
    let found = w.store.own_picture(&w.api, &pack.id).await.unwrap();
    let found = found.unwrap();
    assert_eq!(found.icon, "L2ljb24ucG5n");
    assert_eq!(found.behind.as_deref(), Some("L25pY2UucG5n"));
    assert_eq!(w.store.own_picture(&w.api, &pack.id).await.unwrap(), None);
}

/// Talks to the real Modrinth.
#[tokio::test]
#[ignore = "needs the internet"]
async fn live_look_up_a_modpack_and_its_makers() {
    let api = Api::new(crate::Endpoints::default()).unwrap();
    let link = InstallLink::read("modrinth://modpack/fabulously-optimized").unwrap();
    let found = api.follow_install_link(&link).await.unwrap().unwrap();
    assert_eq!(found.kind, PageKind::Modpack);
    let versions = api.modpack_versions(&found.project).await.unwrap();
    let contents = api.modpack_contents(&versions[0].id).await.unwrap();
    assert!(contents.items.len() > 20);
    let page = api.project_page(&found.project).await.unwrap();
    let group = page.organization.unwrap();
    let group = api.maker(MakerKind::Organization, &group.id).await.unwrap();
    assert!(group.projects.iter().any(|p| p.project_id == found.project));
    let maker = api.maker(MakerKind::User, &page.members[0].id).await;
    assert!(!maker.unwrap().projects.is_empty());
}
