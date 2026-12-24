//! What a pack file can hold besides mods and their settings. Things that belong
//! to the pack go in unless the player says no. Things that can be private, and
//! things Packyard doesn't know, only go in when the player says so.

use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

use serde::Serialize;
use walkdir::WalkDir;

use crate::{Error, Result, mrpack::SHARED_FOLDERS};

pub const OPTIONS: &str = "options.txt";
pub const WORLDS: &str = "saves";
/// What Packyard adds to a plain zip. It is in the game folder of someone who
/// unzipped one.
pub const ABOUT_FOLDER: &str = "packyard";

/// The game's own settings, and folders in which mods keep what a pack maker
/// put there.
const PART_OF_PACK: [&str; 13] = [
    OPTIONS,
    "optionsof.txt",
    "optionsshaders.txt",
    "fancymenu_data",
    "global_data_packs",
    "global_packs",
    "global_resource_packs",
    "groovy",
    "moonlight-global-datapacks",
    "openloader",
    "packmenu",
    "patchouli_books",
    "resources",
];
/// Logs and leftovers that are of no use to anyone else, and files that can hold
/// sign-ins, typed commands or who someone plays with. These are never offered.
const NEVER: [&str; 19] = [
    ABOUT_FOLDER,
    "logs",
    "crash-reports",
    "debug",
    "downloads",
    "server-resource-packs",
    ".mixin.out",
    ".fabric",
    ".cache",
    ".sl_password",
    "banned-ips.json",
    "banned-players.json",
    "command_history.txt",
    "realms_persistence.json",
    "servers.dat_old",
    "usercache.json",
    "usernamecache.json",
    "webcache2",
    "whitelist.json",
];
const NEVER_STARTS: [&str; 2] = ["launcher_", "hs_err_pid"];

/// A file or folder at the top of the game folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Extra {
    pub name: String,
    /// Whether it goes in when the player doesn't choose.
    pub included: bool,
}

/// What the player can choose from, the ones that go in by themselves first.
pub fn list(game: &Path) -> Result<Vec<Extra>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(game)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_lowercase();
        if SHARED_FOLDERS.contains(&lower.as_str())
            || NEVER.contains(&lower.as_str())
            || NEVER_STARTS.iter().any(|start| lower.starts_with(start))
            || kind.is_symlink()
            || (kind.is_dir() && !has_files(&entry.path()))
        {
            continue;
        }
        found.push(Extra {
            included: PART_OF_PACK.contains(&lower.as_str()),
            name,
        });
    }
    found.sort_by_key(|e| (!e.included, e.name.to_lowercase()));
    Ok(found)
}

fn has_files(folder: &Path) -> bool {
    let mut entries = WalkDir::new(folder).into_iter().filter_map(|e| e.ok());
    entries.any(|e| e.file_type().is_file())
}

/// The names to put in: what the player chose, or else what belongs in a pack.
pub fn choose(game: &Path, chosen: Option<&[String]>) -> Result<Vec<String>> {
    let all = list(game)?;
    let Some(chosen) = chosen else {
        return Ok(all
            .into_iter()
            .filter(|e| e.included)
            .map(|e| e.name)
            .collect());
    };
    if let Some(gone) = chosen.iter().find(|c| !all.iter().any(|e| e.name == **c)) {
        return Err(Error::msg(format!("{gone} is no longer in this pack")));
    }
    Ok(chosen.to_vec())
}

/// Mods and other packs in the extras that go in by themselves. What the player
/// adds, such as a world with data packs, is up to them.
pub fn packed_files(game: &Path, extras: &[String]) -> Result<HashSet<PathBuf>> {
    let mut found = HashSet::new();
    let known = |name: &&String| PART_OF_PACK.contains(&name.to_lowercase().as_str());
    for name in extras.iter().filter(known) {
        for entry in WalkDir::new(game.join(name)) {
            let entry = entry.map_err(io::Error::from)?;
            let ending = entry.path().extension().unwrap_or_default();
            let packed = ending.eq_ignore_ascii_case("jar") || ending.eq_ignore_ascii_case("zip");
            if let (true, Ok(relative)) = (packed, entry.path().strip_prefix(game)) {
                found.insert(relative.to_owned());
            }
        }
    }
    Ok(found)
}

/// The game's settings also remember the server the player last typed in.
pub fn without_server(options: &[u8]) -> Vec<u8> {
    let lines = options.split_inclusive(|b| *b == b'\n');
    let keep = lines.filter(|line| !line.starts_with(b"lastServer:"));
    keep.flatten().copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forgets_the_last_server_only() {
        let clean = |text: &str| String::from_utf8(without_server(text.as_bytes())).unwrap();
        assert_eq!(
            clean("fov:0.5\r\nlastServer:play.example.com\r\nlang:nl_nl\r\n"),
            "fov:0.5\r\nlang:nl_nl\r\n"
        );
        assert_eq!(clean("lastServer:1.2.3.4"), "");
        assert_eq!(clean("key_x:lastServer:"), "key_x:lastServer:");
    }
}
