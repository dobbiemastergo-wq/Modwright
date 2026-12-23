use std::collections::BTreeMap;

use super::*;
use crate::{Origin, Source};

impl World {
    /// The files a pack had when it was installed.
    fn record(&self, pack: &Pack) -> BTreeMap<String, String> {
        let id = &pack.origin.as_ref().unwrap().record;
        let folder = self.store.folder(&pack.id).unwrap();
        let text = fs::read(folder.join("origins").join(format!("{id}.json"))).unwrap();
        serde_json::from_slice(&text).unwrap()
    }
}

fn sha(body: impl AsRef<[u8]>) -> String {
    hex::encode(Sha512::digest(body))
}

fn source(pack: &Pack) -> &Source {
    &pack.origin.as_ref().unwrap().source
}

#[tokio::test]
async fn remembers_a_pack_file_and_what_was_in_it() {
    let w = World::new().await;
    w.publish("a", json!([])).await;
    let zip = w.zip(
        &w.index(json!([w.index_file("a", "mods/a.jar")])),
        &[("overrides/config/deep/a.toml", "x = 1")],
    );
    let pack = w.store.import(&w.api, &zip, &quiet).await.unwrap();
    let name = zip.file_name().unwrap().to_str().unwrap().to_owned();
    let sha512 = sha(fs::read(&zip).unwrap());
    assert_eq!(*source(&pack), Source::File { name, sha512 });
    let expected = [
        ("config/deep/a.toml", sha("x = 1")),
        ("mods/a.jar", sha("jar of a")),
    ];
    let expected = expected.map(|(path, hash)| (path.to_owned(), hash));
    assert_eq!(w.record(&pack), BTreeMap::from(expected));
    assert_eq!(w.store.get(&pack.id).unwrap(), pack);
}

#[tokio::test]
async fn remembers_a_code_without_the_text_around_it() {
    let w = World::new().await;
    let pack = w.pack().await;
    assert_eq!(pack.origin, None);
    let code = w.store.share(&w.api, &pack.id).await.unwrap().code;
    let pasted = format!("here it is: {code} have fun");
    let copy = w.store.install_shared(&w.api, &pasted, &quiet).await;
    let copy = copy.unwrap();
    assert_eq!(*source(&copy), Source::Code { code });
    assert!(w.record(&copy).is_empty());
}

#[tokio::test]
async fn going_back_to_a_backup_also_goes_back_to_its_origin() {
    let w = World::new().await;
    let zip = w.zip(&w.index(json!([])), &[]);
    let old = w.store.import(&w.api, &zip, &quiet).await.unwrap();
    let backup = w.store.back_up(&old.id).unwrap();
    let folder = w.store.folder(&old.id).unwrap();
    let next = Source::Code { code: "new".into() };
    let new = Pack {
        origin: Some(Origin::save(&folder, next).await.unwrap()),
        ..old.clone()
    };
    write_pack(&folder, &new).unwrap();
    let back = w.store.restore(&old.id, &backup.id, false).unwrap();
    assert_eq!(back.origin, old.origin);
    w.record(&back);
}

#[test]
fn still_reads_packs_from_before_this() {
    let old = r#"{ "id": "x", "name": "Old", "version": "1.0.0", "minecraft": "1.21.1",
        "loader": "fabric", "loader_version": "0.16.14", "files": [] }"#;
    let pack: Pack = serde_json::from_str(old).unwrap();
    assert_eq!(pack.origin, None);
}
