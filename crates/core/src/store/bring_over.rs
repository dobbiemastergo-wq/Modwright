use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

use futures_util::{StreamExt, TryStreamExt, stream};
use uuid::Uuid;
use walkdir::WalkDir;

use super::{Store, write_pack};
use crate::{Api, Error, ModrinthApp, Pack, PackFile, Progress, Result, api::hash_file};

const PARALLEL_COPIES: usize = 6;
/// Folders the game or its mods make again by themselves.
const LEFT_BEHIND: [&str; 4] = ["logs", "crash-reports", ".mixin.out", ".fabric"];
/// Where files from Modrinth can be, with the ending they have when switched on.
const CONTENT: [(&str, &str); 4] = [
    ("mods", "jar"),
    ("resourcepacks", "zip"),
    ("shaderpacks", "zip"),
    ("datapacks", "zip"),
];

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
                "{} has no mod loader that Modwright knows",
                found.name
            ))
        })?;
        let loader_version = match found.loader_version {
            Some(version) => version,
            None => api.loader_version(loader, &found.minecraft).await?,
        };

        // Before copying, because this needs the internet and copying can take long.
        let game = source.clone();
        let hashed = tokio::task::spawn_blocking(move || hash_content(&game))
            .await
            .map_err(io::Error::from)??;
        let pack = Pack {
            id: Uuid::new_v4().to_string(),
            name: found.name,
            version: "1.0.0".into(),
            minecraft: found.minecraft,
            loader,
            loader_version,
            files: recognise(api, hashed).await?,
        };

        let temp = self.temp()?;
        copy_game(&source, &temp.path.join("files"), progress).await?;
        write_pack(&temp.path, &pack)?;
        temp.keep_as(&self.root.join(&pack.id))?;
        Ok(pack)
    }
}

/// Paths of a pack's mods and other content, each with its SHA-512.
pub(super) fn hash_content(game: &Path) -> Result<Vec<(String, String)>> {
    let mut found = Vec::new();
    for (folder, ending) in CONTENT {
        let entries = match fs::read_dir(game.join(folder)) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        for entry in entries {
            let path = entry?.path();
            let on = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(ending));
            if let (true, true, Some(name)) = (on, path.is_file(), path.file_name()) {
                let name = name.to_string_lossy();
                found.push((format!("{folder}/{name}"), hash_file(&path)?.1));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Looks the files up on Modrinth. Files it doesn't know are left out here, but
/// they are still copied and the game still loads them.
async fn recognise(api: &Api, hashed: Vec<(String, String)>) -> Result<Vec<PackFile>> {
    if hashed.is_empty() {
        return Ok(Vec::new());
    }
    let hashes: Vec<String> = hashed.iter().map(|(_, hash)| hash.clone()).collect();
    let versions = api.versions_by_hash(&hashes).await?;
    let ids: HashSet<String> = versions.values().map(|v| v.project_id.clone()).collect();
    let projects = api.projects(&ids.into_iter().collect::<Vec<_>>()).await?;

    let mut files = Vec::new();
    for (path, hash) in hashed {
        let Some(version) = versions.get(&hash) else {
            continue;
        };
        let same = |sha512: &str| sha512.eq_ignore_ascii_case(&hash);
        let Some(file) = version.files.iter().find(|f| same(&f.hashes.sha512)) else {
            continue;
        };
        let project = projects.get(&version.project_id);
        files.push(PackFile {
            path,
            title: project.map_or(file.filename.clone(), |p| p.title.clone()),
            version_number: Some(version.version_number.clone()),
            project_id: Some(version.project_id.clone()),
            version_id: Some(version.id.clone()),
            icon_url: project.and_then(|p| p.icon_url.clone()),
            url: file.url.clone(),
            sha1: file.hashes.sha1.clone(),
            sha512: hash,
            size: file.size,
            automatic: false,
            dependencies: version.dependencies.clone(),
        });
    }
    Ok(files)
}

async fn copy_game(from: &Path, to: &Path, progress: Progress<'_>) -> Result<()> {
    fs::create_dir(to)?;
    let mut jobs = Vec::new();
    // The app links some settings files to a shared copy, so links are followed.
    let entries = WalkDir::new(from)
        .follow_links(true)
        .min_depth(1)
        .into_iter()
        .filter_entry(|e| e.depth() != 1 || !LEFT_BEHIND.iter().any(|name| e.file_name() == *name));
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
