//! Changing a world's settings, getting an inventory back from a backup, and
//! adding maps that someone downloaded.

use super::{
    worlds::{compound, file, gz},
    *,
};
use crate::{
    Carried, RuleChange, WorldChanges,
    nbt::{
        self, Nbt,
        tests::{named, text},
    },
};

impl World {
    fn level(&self, pack: &Pack, folder: &str) -> Nbt {
        let level = Nbt::read(&self.file(pack, &format!("saves/{folder}/level.dat")));
        level.unwrap().get("Data").unwrap().clone()
    }

    fn reasons(&self, pack: &Pack, folder: &str) -> Vec<String> {
        let worlds = self.store.worlds(&pack.id).unwrap();
        let world = worlds.into_iter().find(|w| w.folder == folder).unwrap();
        world.backups.into_iter().map(|b| b.reason).collect()
    }
}

fn rule(id: &str, value: &str) -> RuleChange {
    RuleChange {
        id: id.into(),
        value: value.into(),
    }
}

fn byte(name: &str, value: u8) -> Vec<u8> {
    named(1, name, &[value])
}

fn int(name: &str, value: i32) -> Vec<u8> {
    named(3, name, &value.to_be_bytes())
}

/// A list of compounds.
fn list(name: &str, items: &[Vec<Vec<u8>>]) -> Vec<u8> {
    let count = (items.len() as u32).to_be_bytes();
    let items: Vec<u8> = items
        .iter()
        .flat_map(|item| [&item.concat()[..], &[0]].concat())
        .collect();
    named(9, name, &[&[10][..], &count, &items].concat())
}

#[tokio::test]
async fn changes_the_settings_of_a_world() {
    let w = World::new().await;
    let pack = w.pack().await;
    let rules = [
        named(8, "keepInventory", &text("false")),
        named(8, "randomTickSpeed", &text("3")),
    ];
    let level = [
        named(8, "LevelName", &text("Old")),
        byte("Difficulty", 1),
        byte("allowCommands", 0),
        compound("GameRules", &rules),
        named(6, "BorderSize", &[1; 8]),
    ];
    w.write(&pack, "saves/Home/level.dat", file("Data", &level));
    w.write(&pack, "saves/Home/region/r.0.0.mca", "land");

    let change = |changes: WorldChanges| w.store.change_world_settings(&pack.id, "Home", &changes);
    change(WorldChanges {
        name: Some(" Zoë's 🏡 ".into()),
        difficulty: Some("Hard".into()),
        cheats: Some(true),
        rules: vec![rule("keepInventory", "true"), rule("randomTickSpeed", "20")],
    })
    .unwrap();
    let now = w.level(&pack, "Home");
    assert_eq!(now.text("LevelName"), Some("Zoë's 🏡"));
    assert_eq!(now.number("Difficulty"), Some(3));
    assert!(now.is_true("allowCommands"));
    let rules = now.get("GameRules").unwrap();
    assert_eq!(rules.text("keepInventory"), Some("true"));
    assert_eq!(rules.text("randomTickSpeed"), Some("20"));
    assert!(now.get("BorderSize").is_some());
    let land = w.file(&pack, "saves/Home/region/r.0.0.mca");
    assert_eq!(fs::read_to_string(land).unwrap(), "land");
    assert_eq!(
        w.store.worlds(&pack.id).unwrap()[0].name,
        "Zoë's 🏡",
        "the list shows the new name"
    );

    // The backup has the world as it was, and what goes wrong changes nothing.
    let reasons = ["Before changing the world's settings"];
    assert_eq!(w.reasons(&pack, "Home"), reasons);
    for wrong in [
        rule("keepInventory", "5"),
        rule("randomTickSpeed", "fast"),
        rule("randomTickSpeed", "-1"),
        rule("gone", "true"),
    ] {
        let rules = vec![rule("keepInventory", "false"), wrong];
        let changes = WorldChanges {
            rules,
            ..Default::default()
        };
        assert!(change(changes).is_err());
    }
    let nameless = WorldChanges {
        name: Some("  ".into()),
        ..Default::default()
    };
    assert!(change(nameless).is_err());
    assert_eq!(w.level(&pack, "Home"), now);
    assert_eq!(w.reasons(&pack, "Home"), reasons);
    let backup = w.store.worlds(&pack.id).unwrap()[0].backups[0].id.clone();
    w.store.restore_world(&pack.id, "Home", &backup).unwrap();
    assert_eq!(w.level(&pack, "Home").text("LevelName"), Some("Old"));
}

#[tokio::test]
async fn changes_the_settings_of_a_new_world() {
    let w = World::new().await;
    let pack = w.pack().await;
    let settings = |hardcore| {
        let easy = named(8, "difficulty", &text("easy"));
        let settings = compound("difficulty_settings", &[easy, byte("hardcore", hardcore)]);
        file("Data", &[settings])
    };
    w.write(&pack, "saves/New/level.dat", settings(0));
    let rules = "saves/New/data/minecraft/game_rules.dat";
    let all = [
        byte("minecraft:keep_inventory", 0),
        int("minecraft:max_snow_accumulation_height", 1),
    ];
    w.write(&pack, rules, file("data", &all));

    let snow = |value| rule("minecraft:max_snow_accumulation_height", value);
    let changes = |value| WorldChanges {
        difficulty: Some("Peaceful".into()),
        rules: vec![rule("minecraft:keep_inventory", "true"), snow(value)],
        ..Default::default()
    };
    let change = |changes| {
        w.store
            .change_world_settings(&pack.id, "New", &changes)
            .map_err(|e| e.to_string())
    };
    assert!(change(changes("9")).unwrap_err().contains("from 0 to 8"));
    change(changes("8")).unwrap();
    let level = w.level(&pack, "New");
    let settings_now = level.get("difficulty_settings").unwrap();
    assert_eq!(settings_now.text("difficulty"), Some("peaceful"));
    let now = Nbt::read(&w.file(&pack, rules)).unwrap();
    let now = now.get("data").unwrap();
    assert_eq!(now.get("minecraft:keep_inventory"), Some(&Nbt::Byte(1)));
    let height = now.number("minecraft:max_snow_accumulation_height");
    assert_eq!(height, Some(8));

    w.write(&pack, "saves/New/level.dat", settings(1));
    assert!(change(changes("8")).unwrap_err().contains("hardcore"));
    let about = w.store.world_details(&pack.id, "New", Path::new("no.jar"));
    assert!(about.unwrap().hardcore);
}

fn item(id: &str, count: Vec<u8>) -> Vec<Vec<u8>> {
    vec![named(8, "id", &text(id)), count]
}

fn carried(name: &str, count: i64) -> Carried {
    Carried {
        name: name.into(),
        count,
    }
}

#[tokio::test]
async fn gets_only_an_inventory_back() {
    let w = World::new().await;
    let pack = w.pack().await;
    let id = &pack.id;
    let level = |items: &[Vec<Vec<u8>>], xp, version| {
        let player = [list("Inventory", items), int("XpLevel", xp)];
        let version = int("DataVersion", version);
        file("Data", &[compound("Player", &player), version])
    };
    let stone = || item("minecraft:stone", byte("Count", 64));
    let before = [
        item("minecraft:diamond_sword", byte("Count", 1)),
        stone(),
        stone(),
    ];
    w.write(&pack, "saves/Home/level.dat", level(&before, 30, 3955));
    w.write(&pack, "saves/Home/region/r.0.0.mca", "old");
    w.store.back_up_world(id, "Home").unwrap();
    w.write(&pack, "saves/Home/level.dat", level(&[], 2, 3955));
    w.write(&pack, "saves/Home/region/r.0.0.mca", "new");

    let backup = w.store.worlds(id).unwrap()[0].backups[0].id.clone();
    let look = || w.store.carried_in_backup(id, "Home", &backup);
    assert_eq!(
        look().unwrap(),
        [carried("Diamond sword", 1), carried("Stone", 128)]
    );
    w.store.restore_inventory(id, "Home", &backup).unwrap();
    let raw = |bytes: &[u8]| nbt::raw(bytes, &["Data", "Player", "Inventory"]);
    let now = nbt::unzipped(&w.file(&pack, "saves/Home/level.dat")).unwrap();
    let old = level(&before, 30, 3955);
    assert_eq!(raw(&now), raw(&nbt::unzip(&old[..]).unwrap()));
    let player = w.level(&pack, "Home").get("Player").unwrap().clone();
    assert_eq!(player.number("XpLevel"), Some(2), "only the inventory");
    let land = w.file(&pack, "saves/Home/region/r.0.0.mca");
    assert_eq!(fs::read_to_string(land).unwrap(), "new");
    assert_eq!(
        w.reasons(&pack, "Home")[0],
        "Before getting an inventory back"
    );

    // Another Minecraft writes items in another way.
    w.write(&pack, "saves/Home/level.dat", level(&[], 2, 4325));
    assert!(look().unwrap_err().to_string().contains("another version"));
    assert!(w.store.restore_inventory(id, "Home", &backup).is_err());
    w.write(&pack, "saves/Home/level.dat", file("Data", &[]));
    assert!(look().unwrap_err().to_string().contains("Nobody"));
    assert!(w.store.carried_in_backup(id, "Home", "gone").is_err());
}

#[tokio::test]
async fn gets_an_inventory_back_in_a_new_world() {
    let w = World::new().await;
    let pack = w.pack().await;
    let id = &pack.id;
    let uuid = Uuid::from_u128(0x0123_4567_89ab_cdef_8123_4567_89ab_cdef);
    let whose = [&4_u32.to_be_bytes()[..], uuid.as_bytes()].concat();
    let whose = named(11, "singleplayer_uuid", &whose);
    w.write(&pack, "saves/New/level.dat", file("Data", &[whose]));
    let at = format!("saves/New/players/data/{uuid}.dat");
    let helmet = compound("head", &item("minecraft:iron_helmet", int("count", 1)));
    let player = |parts: &[Vec<u8>]| {
        let version = int("DataVersion", 4786);
        gz(&compound("", &[&[version][..], parts].concat()))
    };
    let stone = item("minecraft:stone", int("count", 3));
    let before = [
        list("Inventory", &[stone]),
        compound("equipment", &[helmet]),
    ];
    w.write(&pack, &at, player(&before));
    w.store.back_up_world(id, "New").unwrap();
    let dirt = item("minecraft:dirt", int("count", 1));
    w.write(&pack, &at, player(&[list("Inventory", &[dirt])]));

    let backup = w.store.worlds(id).unwrap()[0].backups[0].id.clone();
    let look = w.store.carried_in_backup(id, "New", &backup).unwrap();
    assert_eq!(look, [carried("Stone", 3), carried("Iron helmet", 1)]);
    w.store.restore_inventory(id, "New", &backup).unwrap();
    let now = Nbt::read(&w.file(&pack, &at)).unwrap();
    let before = Nbt::parse(&nbt::unzip(&player(&before)[..]).unwrap()).unwrap();
    for part in ["Inventory", "equipment", "DataVersion"] {
        assert_eq!(now.get(part), before.get(part), "{part}");
    }
}

/// The data of a world, for in a zip.
fn level_of(name: &str, minecraft: &str) -> Vec<u8> {
    let version = compound("Version", &[named(8, "Name", &text(minecraft))]);
    file("Data", &[named(8, "LevelName", &text(name)), version])
}

#[tokio::test]
async fn adds_maps_from_zips_and_folders() {
    let w = World::new().await;
    let pack = w.pack().await;
    let id = &pack.id;
    let castle = level_of("§lThe Castle", "1.20.4");
    let inside = w.zip_of(
        "castle v2.zip",
        &[
            ("Read me.txt", b"hi"),
            ("The Castle/level.dat", &castle),
            ("The Castle/region/r.0.0.mca", b"land"),
            ("The Castle/session.lock", b"x"),
            ("__MACOSX/The Castle/level.dat", b"x"),
        ],
    );
    let future = level_of("Tomorrow", "26.1");
    let bare = w.zip_of("-tomorrow.zip", &[("level.dat", &future)]);
    let folder = w.dir.path().join("Unpacked");
    fs::create_dir_all(folder.join("Island/datapacks")).unwrap();
    fs::write(
        folder.join("Island/level.dat"),
        level_of("Island", "1.21.1"),
    )
    .unwrap();
    let mod_file = w.zip_of("a.jar", &[("fabric.mod.json", b"{}")]);
    let bedrock = w.zip_of(
        "bedrock.zip",
        &[("M/level.dat", b"\x0a\0\0\0"), ("M/db/CURRENT", b"x")],
    );
    let modpack = w.zip_of(
        "modpack.zip",
        &[
            ("manifest.json", b"{}"),
            ("overrides/saves/Demo/level.dat", &castle),
        ],
    );

    let all = [&inside, &bare, &folder, &mod_file, &bedrock, &modpack];
    let sorted = w.store.sort_maps(id, &all.map(Clone::clone)).unwrap();
    let maps: Vec<_> = sorted
        .maps
        .iter()
        .map(|m| (m.names.join(", "), m.newer.as_deref()))
        .collect();
    let expected = [
        ("§lThe Castle", None),
        ("Tomorrow", Some("26.1")),
        ("Island", None),
    ];
    assert_eq!(maps, expected.map(|(name, newer)| (name.to_owned(), newer)));
    assert_eq!(sorted.others, [mod_file.clone(), modpack]);
    assert!(
        sorted.refused[0].contains("Bedrock"),
        "{:?}",
        sorted.refused
    );

    assert_eq!(w.store.add_map(id, &inside).unwrap(), ["§lThe Castle"]);
    let land = fs::read(w.file(&pack, "saves/The Castle/region/r.0.0.mca"));
    assert_eq!(land.unwrap(), b"land");
    assert!(!w.file(&pack, "saves/The Castle/session.lock").exists());
    // Pointing at the file inside is the same as at the folder.
    let level = folder.join("Island/level.dat");
    w.store.add_map(id, &level).unwrap();
    w.store.add_map(id, &folder).unwrap();
    w.store.add_map(id, &bare).unwrap();
    assert!(w.store.add_map(id, &mod_file).is_err());
    assert!(w.store.add_map(id, &bedrock).is_err());
    let worlds = w.store.worlds(id).unwrap();
    let mut folders: Vec<_> = worlds.iter().map(|w| w.folder.as_str()).collect();
    folders.sort_unstable();
    assert_eq!(folders, ["Island", "Island (2)", "Map", "The Castle"]);
    assert!(worlds.iter().all(|w| w.can_play && w.backups.is_empty()));
    assert!(folder.join("Island/level.dat").exists());
    let left = fs::read_dir(w.file(&pack, "../world-backups")).unwrap();
    assert_eq!(left.count(), 0);
}

#[tokio::test]
async fn a_map_cannot_put_files_elsewhere() {
    let w = World::new().await;
    let pack = w.pack().await;
    let level = level_of("Trap", "1.21.1");
    let trap = w.zip_of(
        "trap.zip",
        &[
            ("Trap/level.dat", &level),
            ("Trap/../../mods/evil.jar", b"x"),
        ],
    );
    assert!(w.store.add_map(&pack.id, &trap).is_err());
    assert!(!w.file(&pack, "mods/evil.jar").exists());
    assert!(w.store.worlds(&pack.id).unwrap().is_empty());
}
