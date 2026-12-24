//! Mods that are in more than one backup, but only once on the disk.

use super::*;
use crate::file_id::identify;

const LARGE: usize = 100_000;

impl World {
    fn backed_up(&self, pack: &Pack, backup: &Snapshot, name: &str) -> PathBuf {
        let folder = self.store.folder(&pack.id).unwrap();
        folder
            .join("backups")
            .join(&backup.id)
            .join("files")
            .join(name)
    }
}

fn same_file(one: &Path, other: &Path) -> bool {
    identify(one).unwrap().0 == identify(other).unwrap().0
}

#[tokio::test]
async fn backups_share_the_mods_that_are_the_same() {
    let w = World::new().await;
    let (one, two) = (w.pack().await, w.pack().await);
    let (large, other) = ("x".repeat(LARGE), "y".repeat(LARGE));
    for pack in [&one, &two] {
        w.write(pack, "mods/same.jar", &large);
        w.write(pack, "config/same.zip.txt", "setting");
    }
    w.write(&one, "mods/differs.jar", &large);
    w.write(&two, "mods/differs.jar", &other);
    let first = w.store.back_up(&one.id).unwrap();
    // It is still the same mod when it is switched off.
    fs::rename(
        w.file(&one, "mods/same.jar"),
        w.file(&one, "mods/same.jar.disabled"),
    )
    .unwrap();
    let second = w.store.back_up(&one.id).unwrap();
    let third = w.store.back_up(&two.id).unwrap();

    let kept = w.backed_up(&one, &first, "mods/same.jar");
    let off = w.backed_up(&one, &second, "mods/same.jar.disabled");
    assert!(same_file(&kept, &off));
    assert!(same_file(
        &kept,
        &w.backed_up(&two, &third, "mods/same.jar")
    ));
    let differs = |pack, backup| w.backed_up(pack, backup, "mods/differs.jar");
    assert!(!same_file(&differs(&one, &first), &differs(&two, &third)));
    assert_eq!(fs::read_to_string(differs(&two, &third)).unwrap(), other);
    let setting = |pack, backup| w.backed_up(pack, backup, "config/same.zip.txt");
    assert!(!same_file(&setting(&one, &first), &setting(&one, &second)));

    // Each of the three different files counts once: same, and two times differs.
    let all = w.store.storage().unwrap();
    let total: u64 = all.iter().map(|p| p.backups_size).sum();
    assert!((300_000..330_000).contains(&total), "{total}");
    // Deleting the only backup of the second pack gives back what only that has.
    let of_two = all.iter().find(|p| p.id == two.id).unwrap();
    let size = of_two.backups[0].size;
    assert!((100_000..110_000).contains(&size), "{size}");

    // One backup less changes nothing for the others.
    w.store.delete_backups(&one.id, &[first.id]).unwrap();
    assert_eq!(fs::read_to_string(off).unwrap(), large);
}

#[tokio::test]
async fn what_happens_to_a_mod_stays_in_its_own_pack() {
    let w = World::new().await;
    let (one, two) = (w.pack().await, w.pack().await);
    for pack in [&one, &two] {
        w.write(pack, "mods/same.jar", "as it was");
    }
    let backup = w.store.back_up(&one.id).unwrap();
    let copy = w
        .store
        .copy_pack(&one.id, "Copy", false, &quiet)
        .await
        .unwrap();
    w.store.back_up(&two.id).unwrap();
    // Going back puts the mod from the backup in the pack.
    w.store.restore(&one.id, &backup.id, false).unwrap();
    w.store.store_once().unwrap();

    // Another file copied over it in Explorer changes the file itself.
    fs::write(w.file(&one, "mods/same.jar"), "changed").unwrap();
    let kept = w.backed_up(&one, &backup, "mods/same.jar");
    for file in [
        w.file(&two, "mods/same.jar"),
        w.file(&copy, "mods/same.jar"),
        kept,
    ] {
        assert_eq!(fs::read_to_string(&file).unwrap(), "as it was", "{file:?}");
    }
    w.store.restore(&one.id, &backup.id, false).unwrap();
    let back = fs::read_to_string(w.file(&one, "mods/same.jar"));
    assert_eq!(back.unwrap(), "as it was");
}

#[tokio::test]
async fn older_backups_get_smaller_too() {
    let w = World::new().await;
    let pack = w.pack().await;
    w.write(&pack, "mods/same.jar", &"x".repeat(LARGE));
    let backups = [(); 3].map(|()| w.store.back_up(&pack.id).unwrap());
    let files = backups
        .each_ref()
        .map(|b| w.backed_up(&pack, b, "mods/same.jar"));
    // They were made before Packyard did this.
    for file in &files {
        let bytes = fs::read(file).unwrap();
        fs::remove_file(file).unwrap();
        fs::write(file, bytes).unwrap();
    }
    assert!(!same_file(&files[0], &files[1]));
    w.store.store_once().unwrap();
    assert!(same_file(&files[0], &files[1]) && same_file(&files[0], &files[2]));
    let folder = files[2].parent().unwrap();
    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
    assert_eq!(fs::read(&files[2]).unwrap().len(), LARGE);
}
