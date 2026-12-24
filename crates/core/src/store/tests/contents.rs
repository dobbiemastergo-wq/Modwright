//! Resource packs in the game's own settings, groups of mods, and schematics.

use super::{
    updates::{Shop, fabric, jar},
    *,
};
use crate::ModGroup;

const LOOKS: [&str; 3] = [
    "resourcepacks/a.zip",
    "resourcepacks/b.zip",
    "resourcepacks/c.zip",
];

fn owned(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|p| (*p).to_owned()).collect()
}

fn look(format: u32) -> Vec<u8> {
    let about = json!({ "pack": { "pack_format": format, "description": "" } }).to_string();
    jar(&[("pack.mcmeta", about.as_bytes()), ("assets/a", b"")])
}

impl Shop {
    fn outside_file(&self, name: &str, body: &[u8]) -> PathBuf {
        let file = self.w.dir.path().join(name);
        fs::write(&file, body).unwrap();
        file
    }

    async fn drop_files(&self, pack: &Pack, files: &[PathBuf]) -> crate::AddedFiles {
        let added = self.w.store.add_files(&self.w.api, &pack.id, files);
        added.await.unwrap()
    }

    fn options(&self, pack: &Pack) -> String {
        fs::read_to_string(self.w.file(pack, "options.txt")).unwrap()
    }

    fn in_use(&self, pack: &Pack) -> Vec<String> {
        self.w.store.contents(&pack.id).unwrap().in_use
    }

    /// A pack with three resource packs, of which the last isn't for this game.
    async fn pack_with_looks(&self) -> Pack {
        let pack = self.pack_with(&[]).await;
        let files = [
            self.outside_file("a.zip", &look(34)),
            self.outside_file("b.zip", &look(34)),
            self.outside_file("c.zip", &look(15)),
        ];
        self.drop_files(&pack, &files).await.pack
    }
}

#[tokio::test]
async fn new_resource_packs_are_used_by_the_game() {
    let s = Shop::new(Loader::Fabric).await;
    let pack = s.pack_with_looks().await;
    assert_eq!(s.in_use(&pack), LOOKS);
    assert_eq!(
        s.options(&pack),
        "version:3953\n\
         resourcePacks:[\"vanilla\",\"fabric\",\"file/c.zip\",\"file/b.zip\",\"file/a.zip\"]\n\
         incompatibleResourcePacks:[\"file/c.zip\"]\n"
    );
}

#[tokio::test]
async fn switches_and_orders_resource_packs_in_the_game() {
    let s = Shop::new(Loader::Fabric).await;
    let store = &s.w.store;
    let pack = s.pack_with_looks().await;
    s.write(
        &pack,
        "options.txt",
        "version:3955\nfov:0.5\nresourcePacks:[\"vanilla\",\"file/b.zip\",\"fabric\",\"file/mine\",\"file/a.zip\"]\nlang:nl_nl\n",
    );
    assert_eq!(s.in_use(&pack), LOOKS[..2]);

    store.switch(&pack.id, &owned(&LOOKS[2..]), true).unwrap();
    assert_eq!(s.in_use(&pack), [LOOKS[2], LOOKS[0], LOOKS[1]]);
    // What isn't in the pack's list keeps its place.
    let order = owned(&[LOOKS[1], LOOKS[2], LOOKS[0]]);
    let ordered = store.order_resource_packs(&pack.id, &order).unwrap();
    assert_eq!(ordered, order);
    assert_eq!(
        s.options(&pack),
        "version:3955\nfov:0.5\nresourcePacks:[\"vanilla\",\"file/a.zip\",\"fabric\",\"file/mine\",\"file/c.zip\",\"file/b.zip\"]\nlang:nl_nl\nincompatibleResourcePacks:[\"file/c.zip\"]\n"
    );
    assert!(store.order_resource_packs(&pack.id, &order[1..]).is_err());

    // Off means off in the game. The file keeps its name, so it can go on there.
    let off = store.switch(&pack.id, &owned(&LOOKS[..1]), false).unwrap();
    assert_eq!(off.pack, pack);
    assert_eq!(s.in_use(&pack), order[..2]);
    store.switch(&pack.id, &owned(&LOOKS[2..]), false).unwrap();
    assert!(!s.options(&pack).contains("c.zip"));
}

#[tokio::test]
async fn a_resource_pack_stays_on_when_its_file_changes() {
    let s = Shop::new(Loader::Fabric).await;
    let pack = s.pack_with_looks().await;
    let folder = s.w.store.folder(&pack.id).unwrap();
    let mut known = pack.clone();
    known.files[1].project_id = Some("b".into());
    write_pack(&folder, &known).unwrap();
    let mut newer = known.clone();
    newer.files[1].path = "resourcepacks/b-2.zip".into();
    write_pack(&folder, &newer).unwrap();
    assert_eq!(
        s.in_use(&pack),
        [LOOKS[0], "resourcepacks/b-2.zip", LOOKS[2]]
    );

    newer.files.remove(0);
    write_pack(&folder, &newer).unwrap();
    assert!(!s.options(&pack).contains("a.zip"));

    // Once the pack is for an older game, the other one doesn't fit any more.
    newer.minecraft = "1.12.2".into();
    write_pack(&folder, &newer).unwrap();
    assert!(
        s.options(&pack).contains("\"b-2.zip\"]"),
        "{}",
        s.options(&pack)
    );
}

#[tokio::test]
async fn a_resource_pack_brings_the_one_it_needs() {
    let s = Shop::new(Loader::Fabric).await;
    let mut pack = s.pack_with_looks().await;
    pack.files[1].project_id = Some("base".into());
    pack.files[0].dependencies = serde_json::from_value(json!([needs("base")])).unwrap();
    write_pack(&s.w.store.folder(&pack.id).unwrap(), &pack).unwrap();
    let store = &s.w.store;
    store.switch(&pack.id, &owned(&LOOKS), false).unwrap();
    assert!(s.in_use(&pack).is_empty());
    let on = store.switch(&pack.id, &owned(&LOOKS[..1]), true).unwrap();
    assert_eq!(on.also.len(), 1);
    // What it needs goes below it.
    assert_eq!(s.in_use(&pack), LOOKS[..2]);
}

#[tokio::test]
async fn groups_mods_until_the_group_is_empty() {
    let mut s = Shop::new(Loader::Fabric).await;
    for id in ["a", "b", "c"] {
        s.sell(id, 1, fabric(id, "1", json!({})), json!([])).await;
    }
    let pack = s.pack_with(&["a", "b", "c"]).await;
    let store = &s.w.store;
    let save = |old: Option<&str>, name: &str, paths: &[&str]| {
        store.save_mod_group(&pack.id, old, name, &owned(paths))
    };
    let groups = || store.contents(&pack.id).unwrap().groups;
    let group = |name: &str, paths: &[&str]| ModGroup {
        name: name.into(),
        paths: owned(paths),
    };
    save(None, " Looks ", &["mods/a-1.jar", "mods/b-1.jar"]).unwrap();
    save(None, "Building", &["mods/c-1.jar"]).unwrap();
    assert!(save(None, "looks", &["mods/c-1.jar"]).is_err());
    assert!(save(None, "  ", &["mods/c-1.jar"]).is_err());

    // A mod is in one group, and stays there when it is switched off.
    save(Some("Building"), "Build", &["mods/b-1.jar", "mods/c-1.jar"]).unwrap();
    store
        .switch(&pack.id, &owned(&["mods/c-1.jar"]), false)
        .unwrap();
    assert_eq!(
        groups(),
        [
            group("Build", &["mods/b-1.jar", "mods/c-1.jar.disabled"]),
            group("Looks", &["mods/a-1.jar"]),
        ]
    );
    save(Some("Build"), "Build", &[]).unwrap();
    store.remove_file(&pack.id, "mods/a-1.jar").unwrap();
    assert!(groups().is_empty());
}

#[tokio::test]
async fn schematics_need_a_mod_that_opens_them() {
    let s = Shop::new(Loader::Fabric).await;
    let store = &s.w.store;
    let (pack, other) = (s.pack_with(&[]).await, s.pack_with(&[]).await);
    let plans = [
        s.outside_file("house.litematic", b"house"),
        s.outside_file("Tree.schem", b"tree"),
    ];
    let result = s.drop_files(&pack, &plans).await;
    assert_eq!(result.refused.len(), 2);
    assert_eq!(store.contents(&pack.id).unwrap().schematics, None);

    let mods = [
        s.outside_file("litematica.jar", &fabric("litematica", "1", json!({}))),
        s.outside_file("worldedit.jar", &fabric("worldedit", "7", json!({}))),
    ];
    s.drop_files(&pack, &mods).await;
    s.drop_files(&other, &mods[1..]).await;
    assert_eq!(
        s.drop_files(&pack, &plans).await.added,
        ["house.litematic", "Tree.schem"]
    );
    assert_eq!(s.drop_files(&pack, &plans).await.refused.len(), 2);
    s.write(&pack, "schematics/uploaded/Someone/theirs.nbt", "x");
    s.write(&pack, "schematics/old/boat.schem", "x");
    let found = || store.contents(&pack.id).unwrap().schematics.unwrap();
    let listed: Vec<_> = found().into_iter().map(|p| (p.path, p.mods)).collect();
    assert_eq!(
        listed,
        [
            ("schematics/old/boat.schem".into(), vec!["Litematica"]),
            ("schematics/house.litematic".into(), vec!["Litematica"]),
            (
                "config/worldedit/schematics/Tree.schem".into(),
                vec!["WorldEdit"]
            ),
        ]
    );

    let targets = |path: &str| store.schematic_targets(&pack.id, path).unwrap().len();
    assert_eq!((targets(&listed[0].0), targets(&listed[1].0)), (1, 0));
    store
        .copy_schematic(&pack.id, &listed[0].0, &other.id)
        .unwrap();
    assert!(
        s.w.file(&other, "config/worldedit/schematics/boat.schem")
            .is_file()
    );
    assert!(
        store
            .copy_schematic(&pack.id, &listed[1].0, &other.id)
            .is_err()
    );

    store.remove_schematic(&pack.id, &listed[1].0).unwrap();
    assert!(store.remove_schematic(&pack.id, "options.txt").is_err());
    assert_eq!(found().len(), 2);
}
