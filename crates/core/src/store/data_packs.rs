//! The data packs in a world. The game switches a new one on by itself when the
//! world is next opened.

use std::{
    collections::{HashSet, VecDeque},
    fs,
    path::Path,
};

use serde::Serialize;

use super::{Store, discard, download_all, read_pack, worlds::existing};
use crate::{
    Api, Error, PackFile, Progress, Result, Version,
    api::{DATA_PACK_TAGS, VersionFile, hash_file},
    content::recognise,
    halt::WorkFolder,
    join::has_data_packs,
    nbt::Nbt,
    paths::safe_file_name,
    resolve::required,
};

const FOLDER: &str = "datapacks";

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct DataPack {
    /// The name of its file or folder.
    pub file: String,
    pub title: String,
    pub version: Option<String>,
    /// Nothing if Modrinth doesn't know it.
    pub project_id: Option<String>,
    pub icon_url: Option<String>,
    /// False if the player switched it off in the game.
    pub on: bool,
}

/// Downloaded data packs that aren't in the world yet.
pub struct AddingDataPack {
    id: String,
    world: String,
    files: Vec<PackFile>,
    notes: Vec<String>,
    temp: WorkFolder,
}

#[derive(Debug, Serialize)]
pub struct AddedDataPack {
    /// Titles of what it needs and was added with it.
    pub also_added: Vec<String>,
    pub notes: Vec<String>,
}

impl Store {
    pub async fn data_packs(&self, api: &Api, id: &str, world: &str) -> Result<Vec<DataPack>> {
        let world = existing(&self.folder(id)?, world)?;
        let folder = world.join(FOLDER);
        let off = switched_off(&world);
        let names = names_in(&folder)?;
        let known = known(api, &folder, &names).await?;
        let mut all: Vec<_> = names
            .into_iter()
            .map(|file| {
                let found = known.iter().find(|k| k.path == file);
                DataPack {
                    title: found.map_or_else(|| bare(&file).to_owned(), |f| f.title.clone()),
                    version: found.and_then(|f| f.version_number.clone()),
                    project_id: found.and_then(|f| f.project_id.clone()),
                    icon_url: found.and_then(|f| f.icon_url.clone()),
                    on: !off.contains(&format!("file/{file}")),
                    file,
                }
            })
            .collect();
        all.sort_by_key(|pack| pack.title.to_lowercase());
        Ok(all)
    }

    /// Downloads a data pack and those it needs, beside the world.
    pub async fn prepare_data_pack(
        &self,
        api: &Api,
        id: &str,
        world: &str,
        project: &str,
        progress: Progress<'_>,
    ) -> Result<AddingDataPack> {
        let pack = read_pack(&self.ready(id)?)?;
        let folder = existing(&self.folder(id)?, world)?.join(FOLDER);
        if !has_data_packs(&pack.minecraft) {
            return Err(Error::msg("Data packs need Minecraft 1.13 or newer"));
        }
        let is_mod = |project: &str| {
            let same = |f: &&PackFile| f.project_id.as_deref() == Some(project);
            pack.files.iter().filter(same).any(PackFile::is_active_mod)
        };
        if is_mod(project) {
            return Err(Error::msg(
                "This is already in the pack as a mod, so all its worlds have it",
            ));
        }
        let here = known(api, &folder, &names_in(&folder)?).await?;
        let here: HashSet<_> = here.into_iter().filter_map(|f| f.project_id).collect();
        if here.contains(project) {
            return Err(Error::msg("This data pack is already in the world"));
        }

        let mut chosen: Vec<Version> = Vec::new();
        let mut absent = Vec::new();
        let mut seen = HashSet::from([project.to_owned()]);
        let mut queue = VecDeque::from([project.to_owned()]);
        while let Some(next) = queue.pop_front() {
            let best = api.best_version(&next, &pack.minecraft, DATA_PACK_TAGS);
            let Some(version) = best.await?.filter(|v| zip_of(v).is_some()) else {
                absent.push(next);
                continue;
            };
            for needed in required(&version.dependencies) {
                let needed = match (&needed.project_id, &needed.version_id) {
                    (Some(project), _) => project.clone(),
                    (None, Some(version)) => api.version(version).await?.project_id,
                    (None, None) => continue,
                };
                let there = here.contains(&needed) || is_mod(&needed);
                if !there && seen.insert(needed.clone()) {
                    queue.push_back(needed);
                }
            }
            chosen.push(version);
        }
        if absent.iter().any(|a| a == project) {
            return Err(Error::msg(format!(
                "It has no data pack for Minecraft {}",
                pack.minecraft
            )));
        }

        let projects = api.projects(&seen.into_iter().collect::<Vec<_>>()).await?;
        let title = |id: &str| projects.get(id).map_or(id, |p| p.title.as_str()).to_owned();
        let files = chosen.iter().filter_map(|version| {
            let file = zip_of(version)?;
            Some(PackFile {
                path: file.filename.clone(),
                title: title(&version.project_id),
                version_number: Some(version.version_number.clone()),
                project_id: Some(version.project_id.clone()),
                version_id: Some(version.id.clone()),
                icon_url: None,
                url: file.url.clone(),
                sha1: file.hashes.sha1.clone(),
                sha512: file.hashes.sha512.clone(),
                size: file.size,
                automatic: version.project_id != project,
                pinned: false,
                dependencies: Vec::new(),
            })
        });
        let files: Vec<PackFile> = files.collect();
        for file in &files {
            safe_file_name(&file.path)?;
            check_new(&folder, &file.path)?;
        }
        let notes = absent.iter().map(|id| {
            format!(
                "It also needs {}, which isn't a data pack for Minecraft {}. Look for it as a mod.",
                title(id),
                pack.minecraft
            )
        });
        let notes = notes.collect();
        let temp = self.temp()?;
        download_all(api, &files, &temp.path, progress).await?;
        Ok(AddingDataPack {
            id: id.to_owned(),
            world: world.to_owned(),
            files,
            notes,
            temp,
        })
    }

    /// Puts what was downloaded in the world. Either all of it or nothing.
    pub fn finish_data_pack(&self, adding: AddingDataPack) -> Result<AddedDataPack> {
        // The game may have been started while the download ran.
        let world = existing(&self.ready_for_worlds(&adding.id)?, &adding.world)?;
        let folder = world.join(FOLDER);
        fs::create_dir_all(&folder)?;
        for file in &adding.files {
            check_new(&folder, &file.path)?;
        }
        for (i, file) in adding.files.iter().enumerate() {
            let from = adding.temp.path.join(&file.path);
            if let Err(error) = fs::rename(from, folder.join(&file.path)) {
                for done in &adding.files[..i] {
                    let _ = fs::remove_file(folder.join(&done.path));
                }
                return Err(error.into());
            }
        }
        let others = adding.files.iter().filter(|f| f.automatic);
        Ok(AddedDataPack {
            also_added: others.map(|f| f.title.clone()).collect(),
            notes: adding.notes,
        })
    }

    /// Moves a data pack to the Recycle Bin, after a backup of the world if the
    /// player wants one.
    pub fn remove_data_pack(&self, id: &str, world: &str, file: &str, back_up: bool) -> Result<()> {
        let folder = existing(&self.ready_for_worlds(id)?, world)?.join(FOLDER);
        // Only names that were found there, which keeps paths out of here.
        let found = names_in(&folder)?.into_iter().find(|name| name == file);
        let name = found.ok_or_else(|| Error::msg("That data pack is no longer in this world"))?;
        if back_up {
            self.save_world(id, world, &format!("Before removing {}", bare(&name)))?;
        }
        discard(&folder.join(name))
    }
}

fn check_new(folder: &Path, name: &str) -> Result<()> {
    if fs::symlink_metadata(folder.join(name)).is_ok() {
        return Err(Error::msg(format!(
            "There is already a data pack called {name} in this world"
        )));
    }
    Ok(())
}

/// Some projects have their mod and data pack in the same version.
fn zip_of(version: &Version) -> Option<&VersionFile> {
    let is_zip = |f: &&VersionFile| f.filename.to_lowercase().ends_with(".zip");
    let main = version.main_file().filter(is_zip);
    main.or_else(|| version.files.iter().find(is_zip))
}

/// The files and folders that the game sees as a data pack.
fn names_in(folder: &Path) -> Result<Vec<String>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut names = Vec::new();
    for entry in entries {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let zip = path.is_file() && name.to_lowercase().ends_with(".zip");
        if zip || path.join("pack.mcmeta").is_file() {
            names.push(name.to_owned());
        }
    }
    names.sort();
    Ok(names)
}

/// What Modrinth knows about these files. Without internet that is nothing.
async fn known(api: &Api, folder: &Path, names: &[String]) -> Result<Vec<PackFile>> {
    let mut hashed = Vec::new();
    for name in names {
        let path = folder.join(name);
        if path.is_file() {
            hashed.push((name.clone(), hash_file(&path)?.1));
        }
    }
    let found = recognise(api, &hashed).await.unwrap_or_default();
    Ok(found.into_iter().map(|(file, _)| file).collect())
}

fn switched_off(world: &Path) -> HashSet<String> {
    let level = Nbt::read(&world.join("level.dat"));
    let packs = level
        .as_ref()
        .and_then(|l| l.get("Data")?.get("DataPacks")?.get("Disabled"));
    let Some(Nbt::List(all)) = packs else {
        return HashSet::new();
    };
    let names = all.iter().filter_map(|name| match name {
        Nbt::Text(name) => Some(name.clone()),
        _ => None,
    });
    names.collect()
}

fn bare(file: &str) -> &str {
    let end = file.len().saturating_sub(4);
    match file.get(end..) {
        Some(ending) if ending.eq_ignore_ascii_case(".zip") => &file[..end],
        _ => file,
    }
}
