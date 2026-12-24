//! The player's own groups of mods in a pack, such as "Building".

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{
    Store, read_pack,
    settings::{read, write},
    since::key,
};
use crate::{Error, Kind, Pack, Result};

pub(super) const MOD_GROUPS: &str = "mod-groups.json";
const MAX_NAME: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModGroup {
    pub name: String,
    /// The paths of its mods.
    pub paths: Vec<String>,
}

/// How a group is kept. The keys stay the same when a mod is updated.
#[derive(Debug, Serialize, Deserialize)]
struct Saved {
    name: String,
    mods: Vec<String>,
}

fn saved(folder: &Path) -> Vec<Saved> {
    // If they can't be read, the mods are still there.
    let found = read(&folder.join(MOD_GROUPS)).ok().flatten();
    found.unwrap_or_default()
}

/// In the order of their names. A group without mods doesn't exist.
pub(super) fn groups(folder: &Path, pack: &Pack) -> Vec<ModGroup> {
    let mut all: Vec<ModGroup> = saved(folder)
        .into_iter()
        .map(|group| {
            let files = pack.files.iter().filter(|f| group.mods.contains(&key(f)));
            ModGroup {
                name: group.name,
                paths: files.map(|f| f.path.clone()).collect(),
            }
        })
        .filter(|group| !group.paths.is_empty())
        .collect();
    all.sort_by_key(|group| group.name.to_lowercase());
    all
}

impl Store {
    /// Makes a group of these mods, or changes the one called `old`. They leave the
    /// group they were in. Without any mods, the group is gone.
    pub fn save_mod_group(
        &self,
        id: &str,
        old: Option<&str>,
        name: &str,
        paths: &[String],
    ) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::msg("Give the group a name"));
        }
        if name.chars().count() > MAX_NAME {
            return Err(Error::msg("That name is too long"));
        }
        let folder = self.folder(id)?;
        let pack = read_pack(&folder)?;
        let mods = pack.files.iter().filter(|f| Kind::of(f) == Some(Kind::Mod));
        let (chosen, others): (Vec<_>, Vec<_>) = mods.partition(|f| paths.contains(&f.path));
        let chosen: Vec<String> = chosen.into_iter().map(key).collect();
        let others: Vec<String> = others.into_iter().map(key).collect();

        let mut all = saved(&folder);
        all.retain(|group| Some(group.name.as_str()) != old);
        for group in &mut all {
            group.mods.retain(|m| others.contains(m));
        }
        all.retain(|group| !group.mods.is_empty());
        if all
            .iter()
            .any(|g| g.name.to_lowercase() == name.to_lowercase())
        {
            return Err(Error::msg(format!(
                "There is already a group called {name}"
            )));
        }
        if !chosen.is_empty() {
            all.push(Saved {
                name: name.to_owned(),
                mods: chosen,
            });
        }
        write(&folder.join(MOD_GROUPS), &serde_json::to_vec_pretty(&all)?)
    }
}
