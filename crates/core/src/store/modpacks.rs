use std::path::{Path, PathBuf};

use super::{Source, Store, download_all};
use crate::{Api, Error, Pack, PackFile, Progress, Result, Version, modpacks::pack_file};

impl Store {
    /// Downloads a modpack from Modrinth and imports it as a new pack.
    pub async fn install_modpack(
        &self,
        api: &Api,
        project: &str,
        minecraft: Option<&str>,
        progress: Progress<'_>,
    ) -> Result<Pack> {
        let version = api
            .best_modpack_version(project, minecraft)
            .await?
            .ok_or_else(|| {
                Error::msg(match minecraft {
                    Some(m) => format!("This modpack has no version for Minecraft {m}"),
                    None => "This modpack has nothing to install yet".to_owned(),
                })
            })?;
        self.install_version(api, &version, progress).await
    }

    /// The same, but the version that the player chose.
    pub async fn install_modpack_version(
        &self,
        api: &Api,
        version: &str,
        progress: Progress<'_>,
    ) -> Result<Pack> {
        let version = api.version(version).await?;
        self.install_version(api, &version, progress).await
    }

    async fn install_version(
        &self,
        api: &Api,
        version: &Version,
        progress: Progress<'_>,
    ) -> Result<Pack> {
        let source = Source::Modrinth {
            project: version.project_id.clone(),
            version: version.id.clone(),
        };
        let temp = self.temp()?;
        let file = fetch_pack_file(api, version, &temp.path).await?;
        Ok(self.import_as(api, &file, source, progress).await?.pack)
    }
}

/// Downloads the pack file of a modpack version into this folder.
pub(super) async fn fetch_pack_file(
    api: &Api,
    version: &Version,
    folder: &Path,
) -> Result<PathBuf> {
    let file =
        pack_file(version).ok_or_else(|| Error::msg("This modpack has no pack file to install"))?;
    let name = "pack.mrpack";
    let download = PackFile {
        path: name.into(),
        title: "the modpack".into(),
        version_number: None,
        project_id: None,
        version_id: None,
        icon_url: None,
        url: file.url.clone(),
        sha1: file.hashes.sha1.clone(),
        sha512: file.hashes.sha512.clone(),
        size: file.size,
        automatic: false,
        pinned: false,
        dependencies: Vec::new(),
    };
    // The steps the player sees are the mods, which come next.
    download_all(api, &[download], folder, &|_, _| {}).await?;
    Ok(folder.join(name))
}
