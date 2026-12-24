use super::{
    updates::{Shop, fabric},
    *,
};
use crate::ConfigValue;

const FILE: &str = "{\n  \"fog\": true,\n  \"distance\": 12\n}";

async fn with_settings() -> (Shop, Pack) {
    let mut s = Shop::new(Loader::Fabric).await;
    s.sell("a", 1, fabric("a-mod", "1", json!({})), json!([]))
        .await;
    s.sell("b", 1, fabric("a-mod-extra", "1", json!({})), json!([]))
        .await;
    let pack = s.pack_with(&["a", "b"]).await;
    s.write(&pack, "config/a-mod-client.json", FILE);
    (s, pack)
}

fn name(name: &str) -> Vec<String> {
    vec![name.to_owned()]
}

fn flip(s: &Shop, pack: &Pack, to: bool) -> Result<ConfigChanged> {
    let (from, to) = (ConfigValue::Switch(!to), ConfigValue::Switch(to));
    let path = "a-mod-client.json";
    let store = &s.w.store;
    store.change_mod_setting(&pack.id, path, &name("fog"), &from, &to)
}

#[tokio::test]
async fn finds_the_settings_of_each_mod() {
    let (s, pack) = with_settings().await;
    s.write(&pack, "config/a-mod-extra/common.toml", "x = 1\n");
    s.write(&pack, "config/a_mod_presets.txt", "hello");
    s.write(&pack, "config/broken.json", "{");
    s.write(&pack, "config/data.bin", "x");
    fs::write(s.w.file(&pack, "config/odd.json"), [0xff, 0xfe]).unwrap();
    let page = s.w.store.mod_settings(&pack.id).unwrap();
    let files: Vec<_> = page
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.title.as_deref(), f.settings.len()))
        .collect();
    assert_eq!(
        files,
        [
            ("a-mod-client.json", Some("A"), 2),
            ("a-mod-extra/common.toml", Some("B"), 1),
            ("a_mod_presets.txt", None, 0),
            ("broken.json", None, 0),
        ]
    );
    assert_eq!(page.undo, None);
}

#[tokio::test]
async fn changes_settings_and_undoes_them_in_turn() {
    let (s, pack) = with_settings().await;
    let read = || s.read(&pack, "config/a-mod-client.json").unwrap();
    let changed = flip(&s, &pack, false).unwrap();
    assert_eq!(changed.settings[0].value, ConfigValue::Switch(false));
    assert_eq!(changed.undo.unwrap().name, Some(name("fog")));
    assert_eq!(read(), FILE.replace("true", "false"));
    assert!(flip(&s, &pack, false).is_err(), "it isn't on any more");

    let store = &s.w.store;
    let (path, now) = ("a-mod-client.json", read());
    let save = |to: &str| store.save_mod_settings_text(&pack.id, path, &now, to);
    let error = save("{\n  \"fog\": \n}").unwrap_err().to_string();
    assert!(error.contains("line 3"), "{error}");
    save("{ \"new\": 1 }").unwrap();
    assert!(save("{}").is_err(), "it started from another text");

    store.undo_mod_settings(&pack.id).unwrap();
    assert_eq!(read(), now);
    let undone = store.undo_mod_settings(&pack.id).unwrap();
    assert_eq!(read(), FILE);
    assert_eq!(undone.undo, None);
    assert!(store.undo_mod_settings(&pack.id).is_err());
    assert_eq!(s.mods(&pack), ["a-1.jar", "b-1.jar"]);
}

#[tokio::test]
async fn undoing_keeps_what_the_game_changed() {
    let (s, pack) = with_settings().await;
    let path = "config/a-mod-client.json";
    flip(&s, &pack, false).unwrap();
    // The mod wrote its file again, with more in it.
    s.write(&pack, path, "{\"distance\":20,\"fog\":false,\"more\":1}");
    s.w.store.undo_mod_settings(&pack.id).unwrap();
    let now = "{\"distance\":20,\"fog\":true,\"more\":1}";
    assert_eq!(s.read(&pack, path).unwrap(), now);

    flip(&s, &pack, false).unwrap();
    s.write(&pack, path, now);
    assert!(s.w.store.undo_mod_settings(&pack.id).is_err());
    assert_eq!(s.read(&pack, path).unwrap(), now);
    // It isn't in the way of anything.
    assert_eq!(s.w.store.mod_settings(&pack.id).unwrap().undo, None);
}

#[tokio::test]
async fn stays_in_the_config_folder_and_keeps_line_ends() {
    let (s, pack) = with_settings().await;
    let store = &s.w.store;
    assert!(store.mod_settings_text(&pack.id, "../options.txt").is_err());
    assert!(store.mod_settings_text(&pack.id, "gone.json").is_err());
    s.write(&pack, "config/x.txt", "a\r\nb\r\n");
    let save = store.save_mod_settings_text(&pack.id, "x.txt", "a\nb\n", "a\nc\n");
    save.unwrap();
    assert_eq!(s.read(&pack, "config/x.txt").unwrap(), "a\r\nc\r\n");
}
