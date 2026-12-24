use std::path::{Path, PathBuf};

use super::{Store, culprit::is_searching, read_pack, zipping::looks};
use crate::{
    Api, Pack, Result, curseforge,
    extras::{self, Extra, WORLDS},
    mrpack,
};

impl Store {
    /// What can go in a pack file besides mods and their settings.
    pub fn extras(&self, id: &str) -> Result<Vec<Extra>> {
        extras::list(&self.game_folder(id)?)
    }

    /// Makes a Modrinth pack. Without a choice of extras, only the ones that
    /// belong in every pack go in. The same goes for the other kind.
    pub fn export_with(
        &self,
        api: &Api,
        id: &str,
        extras: Option<&[String]>,
        to: &Path,
    ) -> Result<()> {
        let (pack, game, extras) = self.parts(id, extras)?;
        let looks = looks(&self.folder(id)?)?;
        mrpack::export(api, &pack, &game, &extras, looks, to)
    }

    pub async fn export_curseforge(&self, api: &Api, id: &str, to: &Path) -> Result<Vec<String>> {
        self.export_curseforge_with(api, id, None, to).await
    }

    /// Returns the names of files that couldn't be put in.
    pub async fn export_curseforge_with(
        &self,
        api: &Api,
        id: &str,
        extras: Option<&[String]>,
        to: &Path,
    ) -> Result<Vec<String>> {
        let (pack, game, extras) = self.parts(id, extras)?;
        curseforge::export(api, &pack, &self.missing(id)?, &game, &extras, to).await
    }

    pub(super) fn parts(
        &self,
        id: &str,
        extras: Option<&[String]>,
    ) -> Result<(Pack, PathBuf, Vec<String>)> {
        let folder = self.folder(id)?;
        let game = folder.join("files");
        let extras = extras::choose(&game, extras)?;
        // A world that is being played would end up half saved in the file.
        // While a broken mod is being found, some mods and all worlds are elsewhere.
        let has_worlds = extras.iter().any(|name| name.eq_ignore_ascii_case(WORLDS));
        if has_worlds || is_searching(&folder) {
            self.ready(id)?;
        }
        Ok((read_pack(&folder)?, game, extras))
    }
}
