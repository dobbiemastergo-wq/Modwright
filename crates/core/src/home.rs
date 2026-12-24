//! The folder that everything is kept in, and moving it from its old name.

use std::{
    fs, io,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use crate::{Launcher, Result, game, handoff, packs_folder::PLACE};

/// Where packs and skins are kept, in the player's own folder.
///
/// The app used to be called Modwright, and had a folder with that name. It gets
/// the new name here, or the next time if something is using it now. Has to be
/// called before anything else opens the folder.
pub fn data_folder(home: &Path) -> PathBuf {
    settle(home, Launcher::find().ok().as_ref(), &is_busy)
}

/// The launcher writes its list when it closes, over any change made before that.
pub(crate) fn is_busy() -> bool {
    handoff::is_running()
        || game::any_running()
        || !handoff::processes_named(&["modwright.exe"]).is_empty()
}

fn settle(home: &Path, launcher: Option<&Launcher>, busy: &dyn Fn() -> bool) -> PathBuf {
    let (old, new) = (home.join("Modwright"), home.join("Packyard"));
    if in_use(&new) {
        // Unless the PC went off during a move, there is nothing left to do. If
        // this fails, Packyard still works, and it is tried again the next time.
        if let Some(launcher) = launcher
            && launcher.points_into(&old, &new)
            && !busy()
        {
            let _ = launcher.follow_move(&old, &new);
        }
        return new;
    }
    if !in_use(&old) {
        return new;
    }
    // If this fails, everything is back where it was.
    if !busy() {
        let _ = move_over(&old, &new, launcher);
    }
    if in_use(&new) { new } else { old }
}

fn in_use(folder: &Path) -> bool {
    // The packs themselves can be somewhere else.
    folder.join("packs").is_dir() || folder.join(PLACE).is_file()
}

fn move_over(old: &Path, new: &Path, launcher: Option<&Launcher>) -> Result<()> {
    // Only works if it is empty. A folder of the player's own stays as it is.
    if new.exists() {
        fs::remove_dir(new)?;
    }
    rename(old, new)?;
    let Some(launcher) = launcher else {
        return Ok(());
    };
    let followed = launcher.follow_move(old, new);
    // The launcher would start new, empty games for the packs it can't find.
    if followed.is_err() && rename(new, old).is_ok() {
        let _ = launcher.follow_move(new, old);
    }
    followed
}

/// Gives the whole folder another name in one go, so that it is never half moved.
/// Windows refuses while a file in it is open, which a virus scanner can cause for
/// a moment.
pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::rename(from, to) {
            Err(_) if tries < 5 => tries += 1,
            result => return result,
        }
        thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use tempfile::TempDir;

    use super::*;

    const LISTS: [&str; 2] = [
        "launcher_profiles.json",
        "launcher_profiles_microsoft_store.json",
    ];

    struct Pc {
        dir: TempDir,
        launcher: Launcher,
    }

    impl Pc {
        /// Has one pack with a world, which the launcher knows.
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let minecraft = dir.path().join(".minecraft");
            fs::create_dir(&minecraft).unwrap();
            let pc = Self {
                launcher: Launcher::at(minecraft, true),
                dir,
            };
            let world = pc.old().join("packs/a/files/saves/World");
            fs::create_dir_all(&world).unwrap();
            fs::write(world.join("level.dat"), "my world").unwrap();
            fs::create_dir(pc.old().join("skins")).unwrap();
            for list in LISTS {
                pc.write_list(list, &pc.old());
            }
            pc
        }

        fn write_list(&self, list: &str, home: &Path) {
            let list = self.dir.path().join(".minecraft").join(list);
            let profiles = json!({
                "modwright-a": { "name": "A", "gameDir": home.join("packs/a/files") },
                "own": { "name": "Mine", "gameDir": self.dir.path().join("My game") },
                "plain": { "name": "Latest" },
            });
            let root = json!({ "profiles": profiles, "version": 3 });
            fs::write(list, root.to_string()).unwrap();
        }

        fn old(&self) -> PathBuf {
            self.dir.path().join("Modwright")
        }

        fn new_folder(&self) -> PathBuf {
            self.dir.path().join("Packyard")
        }

        fn settle(&self, busy: bool) -> PathBuf {
            settle(self.dir.path(), Some(&self.launcher), &|| busy)
        }

        fn profile(&self, list: &str, name: &str) -> Value {
            let list = self.dir.path().join(".minecraft").join(list);
            let root: Value = serde_json::from_slice(&fs::read(list).unwrap()).unwrap();
            root["profiles"][name].clone()
        }

        /// Everything is in this folder, only there, and the launcher knows.
        fn assert_all_in(&self, home: &Path) {
            let world = home.join("packs/a/files/saves/World/level.dat");
            assert_eq!(fs::read_to_string(world).unwrap(), "my world");
            assert!(home.join("skins").is_dir());
            assert!(!(self.old().exists() && self.new_folder().exists()));
            self.assert_launcher_knows(home);
        }

        fn assert_launcher_knows(&self, home: &Path) {
            for list in LISTS {
                assert_eq!(
                    self.profile(list, "modwright-a")["gameDir"],
                    json!(home.join("packs/a/files")),
                    "{list}"
                );
                let own = self.dir.path().join("My game");
                assert_eq!(self.profile(list, "own")["gameDir"], json!(own));
            }
        }
    }

    #[test]
    fn new_players_get_the_new_folder() {
        let home = tempfile::tempdir().unwrap();
        let folder = settle(home.path(), None, &|| false);
        assert_eq!(folder, home.path().join("Packyard"));
    }

    #[test]
    fn moves_everything_and_tells_the_launcher() {
        let pc = Pc::new();
        fs::create_dir(pc.new_folder()).unwrap(); // Empty, so it isn't in the way.
        assert_eq!(pc.settle(false), pc.new_folder());
        pc.assert_all_in(&pc.new_folder());
        assert_eq!(pc.settle(false), pc.new_folder());
        pc.assert_all_in(&pc.new_folder());
    }

    #[test]
    fn waits_while_the_game_or_the_launcher_is_open() {
        let pc = Pc::new();
        assert_eq!(pc.settle(true), pc.old());
        pc.assert_all_in(&pc.old());
        assert_eq!(pc.settle(false), pc.new_folder());
        pc.assert_all_in(&pc.new_folder());
    }

    #[test]
    fn finishes_a_move_that_was_interrupted() {
        let pc = Pc::new();
        // The PC went off after the first of the two lists.
        fs::rename(pc.old(), pc.new_folder()).unwrap();
        pc.write_list(LISTS[0], &pc.new_folder());
        assert_eq!(pc.settle(true), pc.new_folder(), "the packs are there");
        assert_eq!(pc.settle(false), pc.new_folder());
        pc.assert_all_in(&pc.new_folder());
    }

    #[test]
    fn undoes_a_move_that_the_launcher_cannot_follow() {
        let pc = Pc::new();
        let second = pc.dir.path().join(".minecraft").join(LISTS[1]);
        fs::write(&second, "{ damaged").unwrap();
        assert_eq!(pc.settle(false), pc.old());
        assert_eq!(fs::read_to_string(&second).unwrap(), "{ damaged");
        pc.write_list(LISTS[1], &pc.old());
        pc.assert_all_in(&pc.old());
    }

    #[test]
    fn leaves_other_folders_alone() {
        // The player has something of their own with the new name.
        let pc = Pc::new();
        fs::create_dir(pc.new_folder()).unwrap();
        fs::write(pc.new_folder().join("notes.txt"), "mine").unwrap();
        assert_eq!(pc.settle(false), pc.old());
        pc.assert_launcher_knows(&pc.old());

        // Someone used the old app again after the move, and made a pack there.
        let pc = Pc::new();
        fs::create_dir_all(pc.new_folder().join("packs/b/files")).unwrap();
        assert_eq!(pc.settle(false), pc.new_folder());
        pc.assert_launcher_knows(&pc.old());
        assert!(pc.old().join("packs/a/files/saves").is_dir());
    }

    #[cfg(windows)]
    #[test]
    fn waits_while_a_file_is_open() {
        use std::os::windows::fs::OpenOptionsExt;
        let pc = Pc::new();
        let world = pc.old().join("packs/a/files/saves/World/level.dat");
        let open = fs::File::options()
            .read(true)
            .share_mode(1)
            .open(world)
            .unwrap();
        assert_eq!(pc.settle(false), pc.old());
        pc.assert_all_in(&pc.old());
        drop(open);
        assert_eq!(pc.settle(false), pc.new_folder());
        pc.assert_all_in(&pc.new_folder());
    }
}
