//! Remembers since when each file has been in a pack, to know which worlds were
//! played with it.

use std::{collections::BTreeMap, fs, path::Path};

use time::OffsetDateTime;

use super::{
    backups::{WORLDS, folders_in},
    merge::bare,
};
use crate::{Pack, PackFile, Result};

const SINCE: &str = "since.json";

/// Seconds since 1970 by [`key`]. A file that isn't in it, or that has 0, may
/// always have been there.
pub(super) type Since = BTreeMap<String, i64>;

/// Stays the same when the file is updated or switched off.
pub(super) fn key(file: &PackFile) -> String {
    file.project_id.clone().unwrap_or_else(|| bare(&file.path))
}

pub(super) fn read(folder: &Path) -> Since {
    let text = fs::read(folder.join(SINCE)).ok();
    text.and_then(|t| serde_json::from_slice(&t).ok())
        .unwrap_or_default()
}

/// Called whenever a pack changes. `before` is nothing for a new pack.
pub(super) fn note(folder: &Path, before: Option<&Pack>, now: &Pack) -> Result<()> {
    // The worlds of a copied pack were played with its mods before the copy was made.
    if before.is_none() && !folders_in(&folder.join("files").join(WORLDS))?.is_empty() {
        return Ok(());
    }
    let keys = |pack: &Pack| pack.files.iter().map(key).collect::<Vec<_>>();
    let (had, have) = (before.map(keys).unwrap_or_default(), keys(now));
    let mut since = read(folder);
    let old = since.clone();
    // Removed files stay in the list, because the worlds stay as well.
    for key in had.iter().filter(|k| !have.contains(k)) {
        since.entry(key.clone()).or_insert(0);
    }
    for key in have.into_iter().filter(|k| !had.contains(k)) {
        let time = || OffsetDateTime::now_utc().unix_timestamp();
        since.entry(key).or_insert_with(time);
    }
    if since != old {
        let temp = folder.join("since.json.tmp");
        fs::write(&temp, serde_json::to_vec_pretty(&since)?)?;
        fs::rename(temp, folder.join(SINCE))?;
    }
    Ok(())
}
