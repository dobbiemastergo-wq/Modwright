use std::{
    fs,
    path::{Path, PathBuf},
};

use futures_util::{StreamExt, TryStreamExt, stream};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    Api, Error, Loader, Pack, PackFile, Progress, Result, mrpack, paths::safe_relative, resolve,
};

mod backups;
mod bring_over;
mod last_run;
mod logs;
mod modpacks;
mod play_time;
mod screenshots;
mod updates;
mod worlds;

pub use backups::{Change, Snapshot};
pub use last_run::{LastRun, RunState, Suspect};
pub use logs::{LogFile, LogKind, LogText};
pub use play_time::PlayTime;
pub use screenshots::Screenshot;
pub use updates::{Applied, Risk, Unchecked, Update, UpdateReport};
pub use worlds::{WorldBackup, WorldInfo};

const PARALLEL_DOWNLOADS: usize = 6;
/// Unfinished work lives in folders with this prefix, so that a crash never
/// leaves a half-made pack in the list.
const TEMP_PREFIX: &str = ".tmp-";

/// The folder that holds every pack:
/// `<root>/<pack id>/pack.json` plus the game folder `<root>/<pack id>/files`.
///
/// Calls that change a pack must not overlap; the app runs them one at a time.
#[derive(Clone)]
pub struct Store {
    root: PathBuf,
}

#[derive(Debug, Serialize)]
pub struct PackList {
    pub packs: Vec<Pack>,
    /// Folders whose `pack.json` can't be read.
    pub unreadable: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct AddOutcome {
    pub pack: Pack,
    /// Titles of the other mods that were added because they are needed.
    pub also_added: Vec<String>,
    pub notes: Vec<String>,
}

impl Store {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root)?;
        for entry in fs::read_dir(&root)? {
            let entry = entry?;
            let name = entry.file_name();
            if name.to_string_lossy().starts_with(TEMP_PREFIX) || name == updates::CACHE {
                fs::remove_dir_all(entry.path())?;
            } else if entry.file_type()?.is_dir() {
                // If this fails, it is tried again before the pack is next changed.
                let _ = backups::recover(&entry.path());
            }
        }
        Ok(Self { root })
    }

    pub fn list(&self) -> Result<PackList> {
        let mut list = PackList {
            packs: Vec::new(),
            unreadable: Vec::new(),
        };
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || !entry.file_type()?.is_dir() {
                continue;
            }
            match read_pack(&entry.path()) {
                Ok(pack) if pack.id == name => list.packs.push(pack),
                _ => list.unreadable.push(name),
            }
        }
        list.packs.sort_by_key(|p| p.name.to_lowercase());
        Ok(list)
    }

    pub fn get(&self, id: &str) -> Result<Pack> {
        read_pack(&self.folder(id)?)
    }

    pub async fn create(
        &self,
        api: &Api,
        name: &str,
        minecraft: &str,
        loader: Loader,
    ) -> Result<Pack> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::msg("Give the pack a name"));
        }
        let pack = Pack {
            id: Uuid::new_v4().to_string(),
            name: name.to_owned(),
            version: "1.0.0".into(),
            minecraft: minecraft.to_owned(),
            loader,
            loader_version: api.loader_version(loader, minecraft).await?,
            files: Vec::new(),
        };
        let temp = self.temp()?;
        fs::create_dir(temp.path.join("files"))?;
        write_pack(&temp.path, &pack)?;
        temp.keep_as(&self.root.join(&pack.id))?;
        Ok(pack)
    }

    /// The folder Minecraft uses for this pack: its mods, settings and worlds.
    pub fn game_folder(&self, id: &str) -> Result<PathBuf> {
        Ok(self.folder(id)?.join("files"))
    }

    /// Moves a pack to the Recycle Bin.
    pub fn delete(&self, id: &str) -> Result<()> {
        discard(&self.folder(id)?)
    }

    /// Adds a mod and everything it needs. Either all of it is added or nothing.
    pub async fn add_mod(
        &self,
        api: &Api,
        id: &str,
        project: &str,
        progress: Progress<'_>,
    ) -> Result<AddOutcome> {
        let folder = self.folder(id)?;
        let mut pack = read_pack(&folder)?;
        let plan = resolve::plan_add(api, &pack, project).await?;
        let game = folder.join("files");
        for file in &plan.files {
            if game.join(safe_relative(&file.path)?).exists() {
                return Err(Error::msg(format!(
                    "There is already a file called {} in this pack",
                    file.path
                )));
            }
        }

        let temp = self.temp()?;
        download_all(api, &plan.files, &temp.path, progress).await?;
        let also_added = plan.files.iter().filter(|f| f.automatic);
        let also_added = also_added.map(|f| f.title.clone()).collect();
        pack.files.extend(plan.files.iter().cloned());

        let mut moved = Vec::new();
        let result = (|| {
            for file in &plan.files {
                let path = safe_relative(&file.path)?;
                let target = game.join(&path);
                fs::create_dir_all(target.parent().unwrap_or(&game))?;
                fs::rename(temp.path.join(&path), &target)?;
                moved.push(target);
            }
            write_pack(&folder, &pack)
        })();
        if let Err(error) = result {
            for file in moved {
                let _ = fs::remove_file(file);
            }
            return Err(error);
        }
        Ok(AddOutcome {
            pack,
            also_added,
            notes: plan.notes,
        })
    }

    /// Takes a file out of the pack and moves it to the Recycle Bin.
    pub fn remove_file(&self, id: &str, path: &str) -> Result<Pack> {
        let folder = self.folder(id)?;
        let mut pack = read_pack(&folder)?;
        let index = pack
            .files
            .iter()
            .position(|f| f.path == path)
            .ok_or_else(|| Error::msg("That file isn't in this pack"))?;
        let on_disk = folder.join("files").join(safe_relative(path)?);
        if on_disk.exists() {
            discard(&on_disk)?;
        }
        pack.files.remove(index);
        write_pack(&folder, &pack)?;
        Ok(pack)
    }

    pub async fn import(&self, api: &Api, file: &Path, progress: Progress<'_>) -> Result<Pack> {
        let temp = self.temp()?;
        let id = Uuid::new_v4().to_string();
        let pack = mrpack::import(api, file, &temp.path, id, progress).await?;
        write_pack(&temp.path, &pack)?;
        temp.keep_as(&self.root.join(&pack.id))?;
        Ok(pack)
    }

    pub fn export(&self, api: &Api, id: &str, to: &Path) -> Result<()> {
        let folder = self.folder(id)?;
        mrpack::export(api, &read_pack(&folder)?, &folder.join("files"), to)
    }

    fn folder(&self, id: &str) -> Result<PathBuf> {
        let missing = || Error::msg("That pack no longer exists");
        // Ids are always UUIDs, which also keeps paths out of here.
        Uuid::try_parse(id).map_err(|_| missing())?;
        let folder = self.root.join(id);
        folder.is_dir().then_some(folder).ok_or_else(missing)
    }

    fn temp(&self) -> Result<Temp> {
        let path = self.root.join(format!("{TEMP_PREFIX}{}", Uuid::new_v4()));
        fs::create_dir(&path)?;
        Ok(Temp { path })
    }
}

/// A work folder that is deleted unless it is turned into the real thing.
struct Temp {
    path: PathBuf,
}

impl Temp {
    fn keep_as(self, target: &Path) -> Result<()> {
        Ok(fs::rename(&self.path, target)?)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub(crate) async fn download_all(
    api: &Api,
    files: &[PackFile],
    folder: &Path,
    progress: Progress<'_>,
) -> Result<()> {
    let mut jobs = Vec::new();
    for file in files {
        let to = folder.join(safe_relative(&file.path)?);
        jobs.push(async move { api.download(file, &to).await });
    }
    progress(0, files.len());
    stream::iter(jobs)
        .buffer_unordered(PARALLEL_DOWNLOADS)
        .try_fold(0, |done, ()| async move {
            progress(done + 1, files.len());
            Ok(done + 1)
        })
        .await?;
    Ok(())
}

fn read_pack(folder: &Path) -> Result<Pack> {
    Ok(serde_json::from_slice(&fs::read(
        folder.join("pack.json"),
    )?)?)
}

/// Writes to a second file first, so a crash can't leave half a `pack.json`.
fn write_pack(folder: &Path, pack: &Pack) -> Result<()> {
    let temp = folder.join("pack.json.tmp");
    fs::write(&temp, serde_json::to_vec_pretty(pack)?)?;
    Ok(fs::rename(temp, folder.join("pack.json"))?)
}

#[cfg(not(test))]
pub(crate) fn discard(path: &Path) -> Result<()> {
    trash::delete(path).map_err(|e| Error::msg(format!("Couldn't move it to the Recycle Bin: {e}")))
}

/// Tests shouldn't fill the Recycle Bin of whoever runs them.
#[cfg(test)]
pub(crate) fn discard(path: &Path) -> Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
