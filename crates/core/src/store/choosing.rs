//! Choosing the version of a file in a pack, and keeping it on that version.

use std::path::PathBuf;

use super::{
    Store, read_pack,
    updates::{Applied, Pick, Update, candidate, examine, why_not},
    write_pack,
};
use crate::{Api, Error, Kind, Pack, Progress, Result};

impl Store {
    /// Says what another version of a file would do to the pack, in the same way as
    /// the update check. It downloads that version, but changes nothing.
    pub async fn check_version(
        &self,
        api: &Api,
        id: &str,
        path: &str,
        version: &str,
        progress: Progress<'_>,
    ) -> Result<Update> {
        let folder = self.folder(id)?;
        let pack = read_pack(&folder)?;
        let game = folder.join("files");
        let file = pack.files.iter().find(|f| f.path == path);
        let file = file.ok_or_else(|| Error::msg("That file isn't in this pack"))?;
        let cannot =
            |why: &str| Error::msg(format!("{} can't get another version. {why}.", file.title));
        if let Some(reason) = why_not(file, &game)? {
            return Err(cannot(reason));
        }
        let hash = file.sha512.to_lowercase();
        let mut known = api.versions_by_hash(std::slice::from_ref(&hash)).await?;
        let (Some(kind), Some(now)) = (Kind::of(file), known.remove(&hash)) else {
            return Err(cannot("It isn't on Modrinth"));
        };
        let next = api.version(version).await?;
        if next.project_id != now.project_id
            || !next.fits(&pack.minecraft, kind.accepted_tags(pack.loader))
        {
            return Err(cannot("That version isn't for this pack"));
        }
        let mut chosen = candidate(api, &pack, file, kind, &now, &next).await?;
        // The player saw that when choosing it.
        chosen.test_version = false;

        let cache = self.version_cache(id);
        let report = examine(api, pack, vec![chosen], &game, &cache, progress).await?;
        let update = report.updates.into_iter().next();
        update.ok_or_else(|| Error::msg("That version couldn't be checked"))
    }

    /// Changes a file to the version that was checked last, after making a backup.
    pub fn apply_version(&self, id: &str, path: &str) -> Result<Applied> {
        let again = "The pack has changed since the check. Check it again.";
        self.apply(
            id,
            Pick::Keys(&[path.to_owned()]),
            &self.version_cache(id),
            "changing",
            again,
        )
    }

    /// Chooses whether the update check leaves a file alone.
    pub fn pin(&self, id: &str, path: &str, pinned: bool) -> Result<Pack> {
        let folder = self.free(id)?;
        let mut pack = read_pack(&folder)?;
        let file = pack.files.iter_mut().find(|f| f.path == path);
        file.ok_or_else(|| Error::msg("That file isn't in this pack"))?
            .pinned = pinned;
        write_pack(&folder, &pack)?;
        Ok(pack)
    }

    /// Apart from the update check, so that they can't be mixed up.
    fn version_cache(&self, id: &str) -> PathBuf {
        self.cache(&format!("{id}-version"))
    }
}
