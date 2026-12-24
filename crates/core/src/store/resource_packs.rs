//! Which resource packs the game uses, and in which order. Only the game's own
//! settings say that: a file in the folder does nothing by itself.

use std::path::Path;

use super::{
    Store, read_pack,
    settings::{read_bytes, write},
    since::key,
};
use crate::{
    Error, Kind, Loader, Pack, PackFile, Result,
    extras::OPTIONS,
    game_options::{ResourcePacks, has_named_packs},
    pack_format::fits,
    paths::safe_relative,
};

/// What the name of a pack in the folder starts with since Minecraft 1.13.
const FILE: &str = "file/";
/// Minecraft's own look, which is always there.
const VANILLA: &str = "vanilla";

/// The paths of a pack's resource packs that the game uses. The first one wins.
pub(super) fn in_use(game: &Path, pack: &Pack) -> Result<Vec<String>> {
    let options = read_bytes(&game.join(OPTIONS))?.unwrap_or_default();
    let used = ResourcePacks::read(&options).used;
    let files = used.iter().rev().filter_map(|name| find(pack, name));
    Ok(files.map(|f| f.path.clone()).collect())
}

/// Makes the game use these, or stop using them. New ones go on top, the first of
/// them highest.
pub(super) fn set(game: &Path, pack: &Pack, paths: &[String], on: bool) -> Result<()> {
    change(game, pack, |packs| {
        let is_asked = |name: &String| {
            let file = find(pack, name);
            file.is_some_and(|f| paths.contains(&f.path))
        };
        if !on {
            packs.used.retain(|name| !is_asked(name));
            return;
        }
        if has_named_packs(&pack.minecraft) {
            // Without these, the game would put its own above the player's.
            let mods = match pack.loader {
                Loader::Fabric | Loader::Quilt => Some("fabric"),
                Loader::Forge | Loader::NeoForge => Some("mod_resources"),
                Loader::Vanilla => None,
            };
            for own in mods.into_iter().chain([VANILLA]) {
                if !packs.used.iter().any(|name| name == own) {
                    let after = packs.used.iter().position(|name| name == VANILLA);
                    packs
                        .used
                        .insert(after.map_or(0, |i| i + 1), own.to_owned());
                }
            }
        }
        let there: Vec<String> = packs.used.iter().filter(|n| is_asked(n)).cloned().collect();
        for path in paths.iter().rev() {
            let name = name_of(path, &pack.minecraft);
            if !there.iter().any(|n| bare(n) == bare(&name)) {
                packs.used.push(name);
            }
        }
    })
}

/// Keeps the game's settings right when files get another name, are removed, or are
/// for another Minecraft from now on.
pub(super) fn follow(game: &Path, before: &Pack, now: &Pack) -> Result<()> {
    let is_look = |f: &&PackFile| Kind::of(f) == Some(Kind::ResourcePack);
    let paths = |pack: &Pack| -> Vec<String> {
        let files = pack.files.iter().filter(is_look);
        files.map(|f| f.path.clone()).collect()
    };
    if (paths(before) == paths(now) && before.minecraft == now.minecraft)
        || !game.join(OPTIONS).is_file()
    {
        return Ok(());
    }
    change(game, now, |packs| {
        let used = std::mem::take(&mut packs.used);
        packs.used.extend(used.into_iter().filter_map(|name| {
            let Some(old) = find(before, &name) else {
                return Some(name);
            };
            // The same file, or else the same project with another version.
            let mut files = now.files.iter().filter(is_look);
            let same = files.clone().find(|f| f.path == old.path);
            let new = same.or_else(|| files.find(|f| key(f) == key(old)))?;
            new.is_on().then(|| name_of(&new.path, &now.minecraft))
        }));
    })
}

impl Store {
    /// Makes the game use every resource pack of a new pack, for when the player
    /// chose them one by one.
    pub fn use_resource_packs(&self, id: &str) -> Result<()> {
        let folder = self.ready(id)?;
        let pack = read_pack(&folder)?;
        let files = pack.files.iter().filter(|f| f.is_on());
        let looks = files.filter(|f| Kind::of(f) == Some(Kind::ResourcePack));
        let looks: Vec<String> = looks.map(|f| f.path.clone()).collect();
        if looks.is_empty() {
            return Ok(());
        }
        set(&folder.join("files"), &pack, &looks, true)
    }

    /// Puts the resource packs that are in use in this order, the winner first.
    /// Those of the game and of mods stay where they are.
    pub fn order_resource_packs(&self, id: &str, paths: &[String]) -> Result<Vec<String>> {
        let folder = self.ready(id)?;
        let (pack, game) = (read_pack(&folder)?, folder.join("files"));
        let sorted = |paths: &[String]| {
            let mut paths = paths.to_vec();
            paths.sort_unstable();
            paths
        };
        if sorted(paths) != sorted(&in_use(&game, &pack)?) {
            return Err(Error::msg(
                "The resource packs were changed in the meantime. Try again.",
            ));
        }
        change(&game, &pack, |packs| {
            let mut next = paths.iter().rev();
            for name in &mut packs.used {
                if find(&pack, name).is_some()
                    && let Some(path) = next.next()
                {
                    *name = name_of(path, &pack.minecraft);
                }
            }
        })?;
        in_use(&game, &pack)
    }
}

fn change(game: &Path, pack: &Pack, edit: impl FnOnce(&mut ResourcePacks)) -> Result<()> {
    let options = read_bytes(&game.join(OPTIONS))?;
    let before = ResourcePacks::read(options.as_deref().unwrap_or_default());
    let mut packs = before.clone();
    edit(&mut packs);
    let used = &packs.used;
    packs
        .accepted
        .retain(|name| used.contains(name) || find(pack, name).is_none());
    // The game drops packs for another version, unless they are in this list. It
    // also drops the ones that are in it and fit.
    for name in &packs.used {
        let Some(file) = find(pack, name) else {
            continue;
        };
        let Some(fits) = fits(&game.join(safe_relative(&file.path)?), &pack.minecraft) else {
            continue;
        };
        packs.accepted.retain(|other| other != name);
        if !fits {
            packs.accepted.push(name.clone());
        }
    }
    if packs != before {
        let text = packs.write(options.as_deref(), &pack.minecraft);
        write(&game.join(OPTIONS), &text)?;
    }
    Ok(())
}

/// The file behind a name in the game's settings, if the pack has it.
fn find<'a>(pack: &'a Pack, name: &str) -> Option<&'a PackFile> {
    let path = format!("{}/{}", Kind::ResourcePack.folder(), bare(name));
    pack.files.iter().find(|f| f.path == path && f.is_on())
}

fn bare(name: &str) -> &str {
    name.strip_prefix(FILE).unwrap_or(name)
}

fn name_of(path: &str, minecraft: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let start = if has_named_packs(minecraft) { FILE } else { "" };
    format!("{start}{name}")
}
