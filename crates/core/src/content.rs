//! Finds out which mods, resource packs and shaders are in a game folder.

use std::{collections::HashSet, fs, io, path::Path};

use crate::{Api, Loader, PackFile, Result, Version, api::hash_file, jar, kind::OFF};

/// Where files from Modrinth can be, with their ending.
pub const CONTENT: [(&str, &str); 4] = [
    ("mods", "jar"),
    ("resourcepacks", "zip"),
    ("shaderpacks", "zip"),
    ("datapacks", "zip"),
];

/// Whether [`hash_content`] would find a file with this path.
pub fn is_content(path: &str) -> bool {
    let bare = Path::new(path.strip_suffix(OFF).unwrap_or(path));
    CONTENT.iter().any(|(folder, ending)| {
        bare.parent() == Some(Path::new(folder))
            && bare
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(ending))
    })
}

/// Paths of a pack's mods and other content, each with its SHA-512. That
/// includes files that are switched off.
pub fn hash_content(game: &Path) -> Result<Vec<(String, String)>> {
    hash_all(game, find_content(game)?)
}

fn hash_all(game: &Path, paths: Vec<String>) -> Result<Vec<(String, String)>> {
    let hash = |path: String| {
        let sha512 = hash_file(&game.join(&path))?.1;
        Ok((path, sha512))
    };
    paths.into_iter().map(hash).collect()
}

fn find_content(game: &Path) -> Result<Vec<String>> {
    let mut found = Vec::new();
    for (folder, ending) in CONTENT {
        let entries = match fs::read_dir(game.join(folder)) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        for entry in entries {
            let path = entry?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let bare = Path::new(name.strip_suffix(OFF).unwrap_or(&name));
            let fits = bare
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(ending));
            if fits && path.is_file() {
                found.push(format!("{folder}/{name}"));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Looks the files up on Modrinth. Files it doesn't know are left out.
pub async fn recognise(api: &Api, hashed: &[(String, String)]) -> Result<Vec<(PackFile, Version)>> {
    if hashed.is_empty() {
        return Ok(Vec::new());
    }
    let hashes: Vec<String> = hashed.iter().map(|(_, hash)| hash.clone()).collect();
    let versions = api.versions_by_hash(&hashes).await?;
    let ids: HashSet<String> = versions.values().map(|v| v.project_id.clone()).collect();
    let projects = api.projects(&ids.into_iter().collect::<Vec<_>>()).await?;

    let mut files = Vec::new();
    for (path, hash) in hashed {
        let Some(version) = versions.get(hash) else {
            continue;
        };
        let same = |sha512: &str| sha512.eq_ignore_ascii_case(hash);
        let Some(file) = version.files.iter().find(|f| same(&f.hashes.sha512)) else {
            continue;
        };
        let project = projects.get(&version.project_id);
        let file = PackFile {
            path: path.clone(),
            title: project.map_or(file.filename.clone(), |p| p.title.clone()),
            version_number: Some(version.version_number.clone()),
            project_id: Some(version.project_id.clone()),
            version_id: Some(version.id.clone()),
            icon_url: project.and_then(|p| p.icon_url.clone()),
            url: file.url.clone(),
            sha1: file.hashes.sha1.clone(),
            sha512: hash.clone(),
            size: file.size,
            automatic: false,
            pinned: false,
            dependencies: version.dependencies.clone(),
        };
        files.push((file, version.clone()));
    }
    Ok(files)
}

/// A file that isn't on Modrinth. It has no address, so sharing the pack as a
/// Modrinth pack puts the file itself in.
pub fn unknown(game: &Path, path: &str, loader: Loader) -> Result<PackFile> {
    let on_disk = game.join(path);
    let (sha1, sha512) = hash_file(&on_disk)?;
    let own = own_mod(&on_disk, loader);
    let name = path.rsplit('/').next().unwrap_or(path);
    Ok(PackFile {
        path: path.to_owned(),
        title: own.as_ref().map_or(name.to_owned(), |m| m.name.clone()),
        version_number: own.and_then(|m| m.version),
        project_id: None,
        version_id: None,
        icon_url: None,
        url: String::new(),
        sha1,
        sha512,
        size: fs::metadata(&on_disk)?.len(),
        automatic: false,
        pinned: false,
        dependencies: Vec::new(),
    })
}

/// The mod that a file is, and not one that is packed inside it.
pub fn own_mod(path: &Path, loader: Loader) -> Option<jar::Mod> {
    jar::read_own(path, loader).ok()?
}

/// Lists everything in the game folder that the pack doesn't list yet.
pub async fn list_rest(
    api: &Api,
    files: &mut Vec<PackFile>,
    game: &Path,
    loader: Loader,
) -> Result<()> {
    let listed: HashSet<String> = files.iter().map(|f| f.path.to_lowercase()).collect();
    let mut rest = find_content(game)?;
    rest.retain(|path| !listed.contains(&path.to_lowercase()));
    let rest = hash_all(game, rest)?;
    // Names and icons are nice to have. The pack works without them.
    let known = recognise(api, &rest).await.unwrap_or_default();
    for (path, _) in rest {
        files.push(match known.iter().find(|(f, _)| f.path == path) {
            Some((file, _)) => file.clone(),
            None => unknown(game, &path, loader)?,
        });
    }
    Ok(())
}
