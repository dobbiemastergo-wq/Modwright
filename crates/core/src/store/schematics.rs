//! Building plans, for packs with a mod that opens them. They are loose files in
//! folders of those mods, so they aren't in the pack's list.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Serialize;
use walkdir::WalkDir;

use super::{Store, TEMP_PREFIX, discard, read_pack};
use crate::{
    Error, Kind, Pack, Result, content::own_mod, paths::safe_file_name, paths::safe_relative,
};

const ENDINGS: [&str; 4] = ["litematic", "schem", "schematic", "nbt"];
/// Most mods share this one.
const SHARED: &str = "schematics";
/// In there: what players on a server sent, which Create looks after itself.
const UPLOADED: &str = "uploaded";

struct Reader {
    title: &'static str,
    project: &'static str,
    id: &'static str,
    folder: &'static str,
    endings: &'static [&'static str],
}

/// A new file goes to the first one that is in the pack and opens it.
const READERS: [Reader; 6] = [
    Reader {
        title: "WorldEdit",
        project: "1u6JkXh5",
        id: "worldedit",
        folder: "config/worldedit/schematics",
        endings: &["schem", "schematic"],
    },
    Reader {
        title: "Litematica",
        project: "bEpr0Arc",
        id: "litematica",
        folder: SHARED,
        endings: &ENDINGS,
    },
    Reader {
        title: "Forgematica",
        project: "dCKRaeBC",
        id: "forgematica",
        folder: SHARED,
        endings: &ENDINGS,
    },
    Reader {
        title: "Create",
        project: "LNytGWDc",
        id: "create",
        folder: SHARED,
        endings: &["nbt"],
    },
    Reader {
        title: "Create",
        project: "Xbc0uyRg",
        id: "create",
        folder: SHARED,
        endings: &["nbt"],
    },
    Reader {
        title: "Schematica",
        project: "eJObCFt0",
        id: "schematica",
        folder: SHARED,
        endings: &["schematic", "nbt"],
    },
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Schematic {
    /// Relative to the game folder, with forward slashes.
    pub path: String,
    pub name: String,
    pub size: u64,
    /// The mods in the pack that open it.
    pub mods: Vec<&'static str>,
}

/// A pack that something can be copied to.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct CopyTarget {
    pub id: String,
    pub name: String,
}

fn ending(name: &str) -> Option<String> {
    let (_, ending) = name.rsplit_once('.')?;
    let ending = ending.to_lowercase();
    ENDINGS.contains(&ending.as_str()).then_some(ending)
}

pub(super) fn is_schematic(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    ending(&name).is_some()
}

/// The mods in the pack that open schematics, also when they are switched off.
fn readers(game: &Path, pack: &Pack) -> Vec<&'static Reader> {
    // Only what Modrinth doesn't know has to be opened to find out what it is.
    let unknown = pack
        .files
        .iter()
        .filter(|f| f.project_id.is_none() && Kind::of(f) == Some(Kind::Mod));
    let ids: Vec<String> = unknown
        .filter_map(|f| own_mod(&game.join(safe_relative(&f.path).ok()?), pack.loader))
        .map(|m| m.id)
        .collect();
    let has = |project: &str| {
        let mut projects = pack.files.iter().filter_map(|f| f.project_id.as_deref());
        projects.any(|p| p == project)
    };
    let mut found: Vec<&Reader> = Vec::new();
    for reader in &READERS {
        let is_new = found.iter().all(|r| r.title != reader.title);
        if is_new && (has(reader.project) || ids.iter().any(|id| id == reader.id)) {
            found.push(reader);
        }
    }
    found
}

/// Nothing if the pack has no mod for them.
pub(super) fn list(game: &Path, pack: &Pack) -> Option<Vec<Schematic>> {
    let readers = readers(game, pack);
    let mut folders: Vec<&str> = readers.iter().map(|r| r.folder).collect();
    folders.dedup();
    if folders.is_empty() {
        return None;
    }
    let mut found = Vec::new();
    for folder in folders {
        let root = game.join(folder);
        let uploaded = root.join(UPLOADED);
        let entries = WalkDir::new(&root)
            .into_iter()
            .filter_entry(|e| e.path() != uploaded);
        for entry in entries.filter_map(|e| e.ok()) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let (Some(ending), true) = (ending(&name), entry.file_type().is_file()) else {
                continue;
            };
            let Ok(inside) = entry.path().strip_prefix(&root) else {
                continue;
            };
            let opens = |r: &&&Reader| r.folder == folder && r.endings.contains(&ending.as_str());
            found.push(Schematic {
                path: format!("{folder}/{}", inside.to_string_lossy().replace('\\', "/")),
                name,
                size: entry.metadata().map_or(0, |info| info.len()),
                mods: readers.iter().filter(opens).map(|r| r.title).collect(),
            });
        }
    }
    found.sort_by_key(|s| s.name.to_lowercase());
    Some(found)
}

/// The folder in the game where this file would go.
fn place(game: &Path, pack: &Pack, name: &str) -> Option<PathBuf> {
    let ending = ending(name)?;
    let readers = readers(game, pack);
    let reader = readers
        .iter()
        .find(|r| r.endings.contains(&ending.as_str()))?;
    Some(game.join(reader.folder))
}

/// Copies a schematic from anywhere into the pack.
pub(super) fn add(game: &Path, pack: &Pack, from: &Path) -> Result<()> {
    let name = from.file_name().unwrap_or_default().to_string_lossy();
    let name = safe_file_name(&name)?;
    let folder = place(game, pack, name).ok_or_else(|| {
        Error::msg(format!(
            "{name} is a schematic. Add a mod that opens it first, such as Litematica."
        ))
    })?;
    let to = folder.join(name);
    if to.exists() {
        return Err(Error::msg(format!("{name} is already in this pack")));
    }
    fs::create_dir_all(&folder)?;
    // The game may be running, and shouldn't see half a file.
    let temp = folder.join(format!("{TEMP_PREFIX}{name}.part"));
    let copied = fs::copy(from, &temp).and_then(|_| fs::rename(&temp, &to));
    if copied.is_err() {
        let _ = fs::remove_file(&temp);
    }
    Ok(copied?)
}

impl Store {
    /// Moves a schematic to the Recycle Bin.
    pub fn remove_schematic(&self, id: &str, path: &str) -> Result<()> {
        discard(&self.schematic(id, path)?)
    }

    /// The other packs that this one can be copied to.
    pub fn schematic_targets(&self, id: &str, path: &str) -> Result<Vec<CopyTarget>> {
        let mut found = Vec::new();
        for pack in self.list()?.packs {
            if pack.id != id && place(&self.game_folder(&pack.id)?, &pack, path).is_some() {
                found.push(CopyTarget {
                    id: pack.id,
                    name: pack.name,
                });
            }
        }
        Ok(found)
    }

    pub fn copy_schematic(&self, id: &str, path: &str, to: &str) -> Result<()> {
        let from = self.schematic(id, path)?;
        let folder = self.free(to)?;
        add(&folder.join("files"), &read_pack(&folder)?, &from)
    }

    /// Only ones that were found there, which keeps paths out of here.
    fn schematic(&self, id: &str, path: &str) -> Result<PathBuf> {
        let folder = self.free(id)?;
        let game = folder.join("files");
        let all = list(&game, &read_pack(&folder)?).unwrap_or_default();
        let found = all.into_iter().find(|s| s.path == path);
        let found = found.ok_or_else(|| Error::msg("That schematic is no longer in this pack"))?;
        Ok(game.join(found.path))
    }
}
