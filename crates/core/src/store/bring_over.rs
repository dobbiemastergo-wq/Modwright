use std::{
    fs, io,
    path::{Path, PathBuf},
};

use futures_util::{StreamExt, TryStreamExt, stream};
use uuid::Uuid;
use walkdir::WalkDir;

use super::{Store, write_pack};
use crate::{
    Api, Error, Loader, ModrinthApp, Pack, Progress, Result,
    content::{hash_content, recognise},
};

const PARALLEL_COPIES: usize = 6;
/// Folders the game or its mods make again by themselves.
pub(crate) const LEFT_BEHIND: [&str; 4] = ["logs", "crash-reports", ".mixin.out", ".fabric"];

impl Store {
    /// Copies a pack from the Modrinth App, with its worlds and settings.
    pub async fn bring_over(
        &self,
        api: &Api,
        app: &ModrinthApp,
        folder: &str,
        progress: Progress<'_>,
    ) -> Result<Pack> {
        let (found, source) = app.pack(folder)?;
        let loader = found.loader.ok_or_else(|| {
            Error::msg(format!(
                "{} uses a mod loader Modwright doesn't know",
                found.name
            ))
        })?;
        let loader_version = match found.loader_version {
            Some(version) if loader != Loader::Vanilla => version,
            _ => api.loader_version(loader, &found.minecraft).await?,
        };

        // Before copying, because this needs the internet and copying can take long.
        let game = source.clone();
        let hashed = tokio::task::spawn_blocking(move || hash_content(&game))
            .await
            .map_err(io::Error::from)??;
        // Files Modrinth doesn't know aren't listed, but they are still copied and
        // the game still loads them.
        let known = recognise(api, &hashed).await?;
        let pack = Pack {
            id: Uuid::new_v4().to_string(),
            name: found.name,
            version: "1.0.0".into(),
            minecraft: found.minecraft,
            loader,
            loader_version,
            files: known.into_iter().map(|(file, _)| file).collect(),
            origin: None,
        };

        let temp = self.temp()?;
        copy_game(&source, &temp.path.join("files"), &LEFT_BEHIND, progress).await?;
        write_pack(&temp.path, &pack)?;
        temp.keep_as(&self.root.join(&pack.id))?;
        Ok(pack)
    }
}

/// Copies a game folder, except for what is called one of `skip` at the top of it.
pub(super) async fn copy_game(
    from: &Path,
    to: &Path,
    skip: &[&str],
    progress: Progress<'_>,
) -> Result<()> {
    fs::create_dir(to)?;
    let mut jobs = Vec::new();
    // The app links some settings files to a shared copy, so links are followed.
    let entries = WalkDir::new(from)
        .follow_links(true)
        .min_depth(1)
        .into_iter()
        .filter_entry(|e| e.depth() != 1 || !skip.iter().any(|name| e.file_name() == *name));
    for entry in entries {
        let entry = entry.map_err(io::Error::from)?;
        let Ok(relative) = entry.path().strip_prefix(from) else {
            continue;
        };
        let target = to.join(relative);
        if entry.file_type().is_dir() {
            fs::create_dir(target)?;
        } else {
            jobs.push(copy_file(entry.path().to_owned(), target));
        }
    }
    let total = jobs.len();
    progress(0, total);
    stream::iter(jobs)
        .buffer_unordered(PARALLEL_COPIES)
        .try_fold(0, |done, ()| async move {
            progress(done + 1, total);
            Ok(done + 1)
        })
        .await?;
    Ok(())
}

async fn copy_file(from: PathBuf, to: PathBuf) -> Result<()> {
    let result = async {
        tokio::fs::copy(&from, &to).await?;
        // The copy keeps this mark, and then the player couldn't remove the mod.
        let mut permissions = tokio::fs::metadata(&to).await?.permissions();
        if permissions.readonly() {
            #[allow(clippy::permissions_set_readonly_false)] // Fine on Windows.
            permissions.set_readonly(false);
            tokio::fs::set_permissions(&to, permissions).await?;
        }
        Ok::<_, io::Error>(())
    };
    result.await.map_err(|e| {
        let name = from.file_name().unwrap_or_default().to_string_lossy();
        Error::msg(format!(
            "Couldn't copy {name}. If this pack is running, close the game and try again. ({e})"
        ))
    })
}
