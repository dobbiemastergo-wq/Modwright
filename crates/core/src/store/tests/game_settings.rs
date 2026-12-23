use super::{servers::list, *};
use crate::{NewPackSettings, StartFrom};

const MINE: &str = "version:3955\nfov:0.5\nkey_key.jump:key.keyboard.j\n";
const THEIRS: &str = "version:3955\nfov:0.0\nkey_key.jump:key.keyboard.space\n";

fn servers(w: &World, pack: &Pack) -> Vec<String> {
    let all = w.store.servers(&pack.id).unwrap();
    all.into_iter().map(|s| s.address).collect()
}

#[tokio::test]
async fn copies_settings_to_other_packs_and_can_undo_that() {
    let w = World::new().await;
    let (mine, theirs, fresh) = (w.pack().await, w.pack().await, w.pack().await);
    let options = |pack: &Pack| fs::read_to_string(w.file(pack, "options.txt")).ok();
    let to = [&theirs, &fresh].map(|p| p.id.clone());
    let error = w.store.copy_game_settings(&mine.id, &to, true);
    assert!(error.unwrap_err().to_string().contains("Play it once"));

    w.write(&mine, "options.txt", MINE);
    w.write(
        &mine,
        "servers.dat",
        list(&[
            ("Mine", "a.example", false),
            ("Both", "b.example", false),
            ("Hidden", "h.example", true),
        ]),
    );
    w.write(&theirs, "options.txt", THEIRS);
    let old_list = list(&[
        ("Theirs", "c.example", false),
        ("Same", "B.example:25565", false),
    ]);
    w.write(&theirs, "servers.dat", &old_list);

    let gone = "6f1c1f0e-0f43-4b4c-9d3b-1f1f6a1f0a11".to_owned();
    let all = [&to[..], &[gone]].concat();
    let copies = w.store.copy_game_settings(&mine.id, &all, true).unwrap();
    let errors: Vec<_> = copies.iter().map(|c| c.error.is_some()).collect();
    assert_eq!(errors, [false, false, true]);
    assert!(copies[0].keys);
    assert_eq!(options(&theirs).as_deref(), Some(MINE));
    assert!(options(&fresh).unwrap().contains("key.keyboard.j"));
    assert_eq!(
        servers(&w, &theirs),
        ["c.example", "b.example", "a.example"]
    );
    assert_eq!(servers(&w, &fresh), ["a.example", "b.example"]);

    for pack in [&theirs, &fresh] {
        assert!(w.store.can_undo_game_settings(&pack.id).unwrap());
        w.store.undo_game_settings(&pack.id).unwrap();
        assert!(!w.store.can_undo_game_settings(&pack.id).unwrap());
    }
    assert_eq!(options(&theirs).as_deref(), Some(THEIRS));
    assert_eq!(fs::read(w.file(&theirs, "servers.dat")).unwrap(), old_list);
    assert_eq!(options(&fresh), None);
    assert!(!w.file(&fresh, "servers.dat").exists());
    assert!(w.store.undo_game_settings(&fresh.id).is_err());
}

#[tokio::test]
async fn new_packs_start_with_the_players_own_settings() {
    let w = World::new().await;
    let minecraft = w.dir.path().join(".minecraft");
    fs::create_dir(&minecraft).unwrap();
    fs::write(minecraft.join("options.txt"), "version:3955\nfov:0.9\n").unwrap();
    let (mine, other) = (w.pack().await, w.pack().await);
    let start = async |from: StartFrom, servers: bool| {
        let settings = NewPackSettings { from, servers };
        w.store.save_new_pack_settings(&settings).unwrap();
        assert_eq!(w.store.new_pack_settings().unwrap(), settings);
        let new = w.pack().await;
        w.store.start_new_pack(&new.id, Some(&minecraft)).unwrap();
        let text = fs::read_to_string(w.file(&new, "options.txt")).unwrap_or_default();
        w.store.delete(&new.id).unwrap();
        text.lines()
            .find(|l| l.starts_with("fov"))
            .map(str::to_owned)
    };
    let fov = |value: &str| Some(format!("fov:{value}"));

    // Nothing was played yet, so there is only the game itself.
    w.write(&mine, "options.txt", MINE);
    assert_eq!(start(StartFrom::Latest, false).await, fov("0.9"));
    w.write(&mine, "logs/latest.log", "x");
    w.write(&other, "options.txt", THEIRS);
    assert_eq!(start(StartFrom::Latest, false).await, fov("0.5"));
    assert_eq!(start(StartFrom::Minecraft, true).await, fov("0.9"));
    assert_eq!(
        start(StartFrom::Pack(other.id.clone()), true).await,
        fov("0.0")
    );
    assert_eq!(start(StartFrom::Nothing, true).await, None);
    w.store.delete(&other.id).unwrap();
    assert_eq!(start(StartFrom::Pack(other.id), false).await, fov("0.5"));

    // A pack that brings its own options keeps them.
    let brought = w.pack().await;
    w.write(&brought, "options.txt", "fov:0.3\n");
    w.write(&mine, "servers.dat", list(&[("Mine", "a.example", false)]));
    let settings = NewPackSettings {
        servers: true,
        ..NewPackSettings::default()
    };
    w.store.save_new_pack_settings(&settings).unwrap();
    w.store.start_new_pack(&brought.id, None).unwrap();
    let options = fs::read_to_string(w.file(&brought, "options.txt")).unwrap();
    assert_eq!(options, "fov:0.3\n");
    assert_eq!(servers(&w, &brought), ["a.example"]);
}
