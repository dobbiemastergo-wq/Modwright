//! Compares a pack's files with what they should be, and puts back the ones that
//! are damaged or gone.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use serde::Serialize;

use super::{
    Store,
    backups::{self, BACKUPS},
    discard, read_pack,
    switching::{Moves, switched},
    write_pack,
};
use crate::{
    Api, Error, Pack, PackFile, Progress, Result,
    api::hash_file,
    archive::Archive,
    content::{recognise, unknown},
    halt,
    paths::safe_relative,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Problem {
    Missing,
    Damaged,
}

/// A file of a pack that isn't as it should be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Broken {
    pub path: String,
    pub title: String,
    pub icon_url: Option<String>,
    pub problem: Problem,
    /// Why it couldn't be put right. Nothing if the player has to give the file
    /// again, because it isn't from Modrinth.
    pub why: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Repaired {
    pub pack: Pack,
    /// How many files were looked at.
    pub checked: usize,
    pub repaired: Vec<Broken>,
    pub left: Vec<Broken>,
}

impl Store {
    /// Looks at every file of the pack. Changes nothing.
    pub fn check_files(&self, id: &str, progress: Progress<'_>) -> Result<Vec<Broken>> {
        let folder = self.folder(id)?;
        let pack = read_pack(&folder)?;
        let game = folder.join("files");
        let mut broken = Vec::new();
        for (i, file) in pack.files.iter().enumerate() {
            halt::check()?;
            progress(i, pack.files.len());
            if let Some(problem) = problem(&pack, file, &game)? {
                broken.push(Broken {
                    path: file.path.clone(),
                    title: file.title.clone(),
                    icon_url: file.icon_url.clone(),
                    problem,
                    why: None,
                });
            }
        }
        progress(pack.files.len(), pack.files.len());
        Ok(broken)
    }

    /// Puts these files right, each as far as that is possible. What was there
    /// goes to the Recycle Bin.
    pub async fn repair_files(
        &self,
        api: &Api,
        id: &str,
        broken: Vec<Broken>,
        progress: Progress<'_>,
    ) -> Result<Repaired> {
        let folder = self.ready(id)?;
        let mut pack = read_pack(&folder)?;
        let checked = pack.files.len();
        let (mut repaired, mut left) = (Vec::new(), Vec::new());
        if broken.is_empty() {
            return Ok(Repaired {
                pack,
                checked,
                repaired,
                left,
            });
        }
        let kept = Kept::find(self, id, &folder);
        let near = api.with_local(kept.by_hash.clone());
        let temp = self.temp()?;
        let total = broken.len();
        let mut ready = Vec::new();
        for (i, mut one) in broken.into_iter().enumerate() {
            progress(i, total);
            let Some(file) = pack.files.iter().find(|f| f.path == one.path) else {
                continue;
            };
            let to = temp.path.join(i.to_string());
            if file.url.is_empty() {
                match kept.get(file, &to) {
                    Some(found) => ready.push((one, found, to)),
                    None => left.push(one),
                }
                continue;
            }
            match near.download(file, &to).await {
                Ok(()) => ready.push((one, file.clone(), to)),
                Err(error) => {
                    one.why = Some(error.to_string());
                    left.push(one);
                }
            }
        }
        progress(total, total);

        // The game may have been started in the meantime.
        self.ready(id)?;
        for (mut one, file, from) in ready {
            let Some(at) = pack.files.iter().position(|f| f.path == one.path) else {
                continue;
            };
            match replace(&folder.join("files"), &file.path, from) {
                Ok(()) => {
                    pack.files[at] = file;
                    repaired.push(one);
                }
                Err(error) => {
                    one.why = Some(error.to_string());
                    left.push(one);
                }
            }
        }
        write_pack(&folder, &pack)?;
        Ok(Repaired {
            pack,
            checked,
            repaired,
            left,
        })
    }

    /// Uses a file from this PC for one that is broken.
    pub async fn replace_file(&self, api: &Api, id: &str, path: &str, from: &Path) -> Result<Pack> {
        let folder = self.ready(id)?;
        let game = folder.join("files");
        let before = read_pack(&folder)?;
        let file = before.files.iter().find(|f| f.path == path);
        let file = file.ok_or_else(|| Error::msg("That file isn't in this pack"))?;
        let name = from.file_name().unwrap_or_default().to_string_lossy();
        let ending = |path: &str| path.rsplit_once('.').map(|(_, e)| e.to_lowercase());
        if ending(&switched(path, true)) != ending(&name) || Archive::open(from).is_err() {
            return Err(Error::msg(format!(
                "{name} is damaged, or isn't the right kind of file"
            )));
        }
        let temp = self.temp()?;
        let copy = temp.path.join(safe_relative(path)?);
        fs::create_dir_all(copy.parent().unwrap_or(&temp.path))?;
        fs::copy(from, &copy)?;
        let listed = unknown(&temp.path, path, before.loader)?;
        let hashed = [(listed.path.clone(), listed.sha512.clone())];
        // Its name and icon are nice to have.
        let known = recognise(api, &hashed).await.unwrap_or_default();
        let fresh = known.into_iter().next().map_or(listed, |(file, _)| file);
        let fresh = PackFile {
            automatic: file.automatic,
            pinned: file.pinned,
            ..fresh
        };

        self.ready(id)?;
        let mut pack = read_pack(&folder)?;
        let at = pack.files.iter().position(|f| f.path == path);
        let at = at.ok_or_else(|| Error::msg("That file isn't in this pack"))?;
        replace(&game, path, copy)?;
        pack.files[at] = fresh;
        write_pack(&folder, &pack)?;
        Ok(pack)
    }
}

fn problem(pack: &Pack, file: &PackFile, game: &Path) -> Result<Option<Problem>> {
    let on_disk = game.join(safe_relative(&file.path)?);
    if !on_disk.is_file() {
        // Switched on or off in the folder, which the pack's list doesn't know yet.
        let other = switched(&file.path, !file.is_on());
        let listed = pack.files.iter().any(|f| f.path == other);
        let there = !listed && game.join(safe_relative(&other)?).is_file();
        return Ok((!there).then_some(Problem::Missing));
    }
    let hash = |path: &Path| hash_file(path).map(|(_, sha512)| sha512);
    let same = fs::metadata(&on_disk)?.len() == file.size
        && hash(&on_disk).is_ok_and(|h| h.eq_ignore_ascii_case(&file.sha512));
    // The player's own files were listed as they are, so they can also have been
    // damaged from the start.
    let whole = same && (!file.url.is_empty() || Archive::open(&on_disk).is_ok());
    Ok((!whole).then_some(Problem::Damaged))
}

/// Puts a file in its place. What was there goes to the Recycle Bin.
fn replace(game: &Path, path: &str, from: PathBuf) -> Result<()> {
    let to = game.join(safe_relative(path)?);
    let mut moves = Moves::default();
    let old = to.with_added_extension("old");
    if to.exists() {
        moves.make(to.clone(), old.clone())?;
    }
    moves.make(from, to)?;
    if old.exists() {
        discard(&old)?;
    }
    moves.keep();
    Ok(())
}

/// Files that are still somewhere else in Packyard: in backups and other packs.
struct Kept {
    by_hash: HashMap<String, PathBuf>,
    /// How the player's own files were listed in backups, newest first.
    own: Vec<(PackFile, PathBuf)>,
}

impl Kept {
    fn find(store: &Store, id: &str, folder: &Path) -> Self {
        let mut kept = Self {
            by_hash: HashMap::new(),
            own: Vec::new(),
        };
        // What can't be read has nothing to offer.
        for backup in backups::list(folder).unwrap_or_default() {
            let folder = folder.join(BACKUPS).join(backup.id);
            if let Ok(pack) = read_pack(&folder) {
                kept.add(&pack, &folder, true);
            }
        }
        for pack in store.list().map(|l| l.packs).unwrap_or_default() {
            if pack.id != id {
                kept.add(&pack, &store.root.join(&pack.id), false);
            }
        }
        kept
    }

    fn add(&mut self, pack: &Pack, folder: &Path, is_backup: bool) {
        for file in &pack.files {
            let Ok(path) = safe_relative(&file.path) else {
                continue;
            };
            let on_disk = folder.join("files").join(path);
            if !on_disk.is_file() {
                continue;
            }
            if is_backup && file.url.is_empty() {
                self.own.push((file.clone(), on_disk.clone()));
            }
            let hash = file.sha512.to_lowercase();
            self.by_hash.entry(hash).or_insert(on_disk);
        }
    }

    /// Copies one of the player's own files, and gives how to list it. A damaged
    /// one can be listed as it is now, so its name in a backup counts too.
    fn get(&self, file: &PackFile, to: &Path) -> Option<PackFile> {
        let bare = |path: &str| switched(path, true);
        let same = self.by_hash.get(&file.sha512.to_lowercase());
        let same = same.map(|path| (file, path));
        let before = self
            .own
            .iter()
            .filter(|(f, _)| bare(&f.path) == bare(&file.path));
        let mut all = same.into_iter().chain(before.map(|(f, path)| (f, path)));
        let (found, _) = all.find(|(found, from)| {
            fs::copy(from, to).is_ok()
                && hash_file(to).is_ok_and(|(_, h)| h.eq_ignore_ascii_case(&found.sha512))
                && Archive::open(to).is_ok()
        })?;
        Some(PackFile {
            path: file.path.clone(),
            automatic: file.automatic,
            pinned: file.pinned,
            ..found.clone()
        })
    }
}
