use super::*;
use crate::Source;

impl World {
    /// Publishes modpack versions as (id, type, day, Minecraft version, file name).
    async fn publish_modpack(&self, zip: &Path, all: &[(&str, &str, u8, &str, &str)]) {
        let body = fs::read(zip).unwrap();
        let versions: Vec<Value> = all
            .iter()
            .map(|(id, kind, day, minecraft, file)| {
                json!({
                    "id": id, "project_id": "modpack", "version_number": id, "version_type": kind,
                    "date_published": format!("2026-01-{day:02}T00:00:00Z"),
                    "game_versions": [minecraft], "loaders": ["fabric"],
                    "files": [{
                        "url": format!("{}/packs/{file}", self.server.uri()),
                        "filename": file, "primary": true, "size": body.len(),
                        "hashes": { "sha1": "", "sha512": hex::encode(Sha512::digest(&body)) },
                    }],
                })
            })
            .collect();
        self.get("/project/modpack/version", json!(versions)).await;
        Mock::given(path("/packs/good.mrpack"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(body))
            .mount(&self.server)
            .await;
    }
}

#[tokio::test]
async fn searches_modpacks_for_known_loaders() {
    let w = World::new().await;
    for (facets, index) in [
        (
            r#"[["project_type:modpack"],["categories:fabric","categories:neoforge","categories:forge","categories:quilt"]]"#,
            "downloads",
        ),
        (
            r#"[["project_type:modpack"],["categories:fabric","categories:neoforge","categories:forge","categories:quilt"],["versions:1.21.1"]]"#,
            "relevance",
        ),
    ] {
        Mock::given(path("/search"))
            .and(query_param("facets", facets))
            .and(query_param("index", index))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({ "hits": [], "offset": 0, "total_hits": 0 })),
            )
            .expect(1)
            .mount(&w.server)
            .await;
    }
    w.api.search_modpacks("", None, 0).await.unwrap();
    w.api
        .search_modpacks("fast", Some("1.21.1"), 0)
        .await
        .unwrap();
}

#[tokio::test]
async fn installs_the_newest_release_of_a_modpack() {
    let w = World::new().await;
    w.publish("a", json!([])).await;
    let zip = w.zip(&w.index(json!([w.index_file("a", "mods/a.jar")])), &[]);
    w.publish_modpack(
        &zip,
        &[
            ("old", "release", 1, "1.21.1", "missing.mrpack"),
            ("new", "release", 2, "1.21.1", "good.mrpack"),
            ("beta", "beta", 3, "1.21.1", "missing.mrpack"),
            ("notes", "release", 4, "1.21.1", "readme.txt"),
        ],
    )
    .await;
    let pack = w
        .store
        .install_modpack(&w.api, "modpack", None, &quiet)
        .await
        .unwrap();
    assert_eq!(pack.name, "Imported");
    let source = Source::Modrinth {
        project: "modpack".into(),
        version: "new".into(),
    };
    assert_eq!(pack.origin.as_ref().unwrap().source, source);
    assert!(w.file(&pack, "mods/a.jar").is_file());
    w.assert_tidy();
}

#[tokio::test]
async fn installs_a_modpack_for_the_chosen_minecraft() {
    let w = World::new().await;
    let zip = w.zip(&w.index(json!([])), &[]);
    w.publish_modpack(
        &zip,
        &[
            ("for-old", "release", 1, "1.21.1", "good.mrpack"),
            ("for-new", "release", 2, "26.1", "missing.mrpack"),
        ],
    )
    .await;
    let install = |minecraft| {
        w.store
            .install_modpack(&w.api, "modpack", Some(minecraft), &quiet)
    };
    install("1.21.1").await.unwrap();
    let error = install("1.7.10").await.unwrap_err().to_string();
    assert_eq!(error, "This modpack has no version for Minecraft 1.7.10");
    w.assert_tidy();
}

#[tokio::test]
async fn installs_the_chosen_version_of_a_modpack() {
    let w = World::new().await;
    let zip = w.zip(&w.index(json!([])), &[]);
    w.publish_modpack(&zip, &[("old", "release", 1, "1.21.1", "good.mrpack")])
        .await;
    let versions: Value = w
        .api
        .get(format!("{}/project/modpack/version", w.server.uri()), &[])
        .await
        .unwrap();
    w.get("/version/old", versions[0].clone()).await;
    let pack = w
        .store
        .install_modpack_version(&w.api, "old", &quiet)
        .await
        .unwrap();
    let source = Source::Modrinth {
        project: "modpack".into(),
        version: "old".into(),
    };
    assert_eq!(pack.origin.unwrap().source, source);
    w.assert_tidy();
}

/// As in Better MC. The hash still says that it's the right file.
#[tokio::test]
async fn installs_a_pack_with_a_size_that_is_a_bit_off() {
    let w = World::new().await;
    w.publish("a", json!([])).await;
    let mut file = w.index_file("a", "mods/a.jar");
    file["fileSize"] = json!(6);
    let zip = w.zip(&w.index(json!([file])), &[]);
    let pack = w.store.import(&w.api, &zip, &quiet).await.unwrap();
    assert_eq!(pack.files[0].size, "jar of a".len() as u64);
    w.assert_tidy();
}
