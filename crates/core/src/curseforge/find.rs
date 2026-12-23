//! Finds the mods of a CurseForge pack on Modrinth.

use std::{
    collections::{HashMap, HashSet},
    path::Path,
    time::Duration,
};

use futures_util::{FutureExt, StreamExt, TryStreamExt, stream};
use serde_json::json;

use super::mod_list::{Entry, Place};
use crate::{
    Api, Error, Kind, Loader, Pack, PackFile, Progress, Project, Result, SearchPage, Version,
    paths::{safe_file_name, safe_relative},
    resolve::{Wanted, plan_all, required},
    store::{Missing, download_all},
};

const PARALLEL: usize = 6;
/// Modrinth allows 300 questions a minute, and large packs need more.
const WAITS: u32 = 6;
const WAIT: Duration = Duration::from_secs(15);

pub struct Found {
    pub missing: Vec<Missing>,
    /// How many mods were found by their name only.
    pub by_name: usize,
}

/// Downloads what Modrinth has and adds it to the pack.
pub async fn add(
    api: &Api,
    pack: &mut Pack,
    wanted: Vec<Entry>,
    game: &Path,
    progress: Progress<'_>,
) -> Result<Found> {
    let slugs: Vec<String> = wanted.iter().filter_map(slug).collect();
    let projects = patiently(|| api.projects(&slugs)).await?;
    let by_slug: HashMap<&str, &Project> = projects
        .values()
        .filter_map(|p| Some((p.slug.as_deref()?, p)))
        .collect();

    let (minecraft, loader) = (pack.minecraft.as_str(), pack.loader);
    let mut looks = Vec::new();
    for entry in &wanted {
        let same_slug = slug(entry).and_then(|s| by_slug.get(s.as_str()).copied());
        let look =
            async move { patiently(|| version_of(api, entry, same_slug, minecraft, loader)).await };
        // The compiler can't follow the lifetimes in here without this.
        looks.push(look.boxed());
    }
    let versions: Vec<Option<Version>> =
        stream::iter(looks).buffered(PARALLEL).try_collect().await?;
    drop(by_slug);

    let ids: Vec<String> = versions
        .iter()
        .flatten()
        .map(|v| v.project_id.clone())
        .collect();
    let projects = patiently(|| api.projects(&ids)).await?;
    let mut have: HashSet<String> = pack
        .files
        .iter()
        .filter_map(|f| f.project_id.clone())
        .collect();
    let mut found = Found {
        missing: Vec::new(),
        by_name: 0,
    };
    let mut files: Vec<PackFile> = Vec::new();
    for (entry, version) in wanted.iter().zip(versions) {
        let Some(version) = version else {
            // It can be in the zip itself, as a file Modrinth doesn't know.
            let there = |f: &PackFile| entry.name.as_ref().is_some_and(|n| same_name(n, &f.title));
            if !pack.files.iter().any(there) {
                found.missing.push(missing(entry));
            }
            continue;
        };
        if !have.insert(version.project_id.clone()) {
            continue;
        }
        let project = projects.get(&version.project_id);
        let file = to_file(&version, project, folder(entry, project))?;
        let taken = |f: &PackFile| f.path.eq_ignore_ascii_case(&file.path);
        if files.iter().chain(&pack.files).any(taken) || game.join(&file.path).exists() {
            continue; // What the zip itself holds goes first.
        }
        if matches!(entry.place, Place::CurseForge { .. }) {
            found.by_name += 1;
        }
        files.push(file);
    }
    let before = pack.files.len();
    pack.files.extend(files);
    // Newer versions can need mods that the pack didn't have.
    let needs = pack.files.iter().flat_map(|f| {
        required(&f.dependencies)
            .filter(|d| d.project_id.is_some() || d.version_id.is_some())
            .filter_map(|d| {
                let kind = Kind::of(f).unwrap_or(Kind::Mod);
                Some(Wanted::needed(d, f.project_id.as_ref()?, kind))
            })
    });
    // One that can't be had doesn't stop the import: checking for updates shows it.
    if let Ok(plan) = plan_all(api, pack, needs.collect()).await {
        let new = |f: &PackFile| {
            let taken = |other: &PackFile| other.path.eq_ignore_ascii_case(&f.path);
            !pack.files.iter().any(taken) && !game.join(&f.path).exists()
        };
        let extra: Vec<PackFile> = plan.files.into_iter().filter(new).collect();
        found.missing.retain(|m| {
            let added = |f: &PackFile| m.name.as_ref().is_some_and(|n| same_name(n, &f.title));
            !extra.iter().any(added)
        });
        pack.files.extend(extra);
    }
    download_all(api, &pack.files[before..], game, progress).await?;
    Ok(found)
}

/// Runs a question again after a while when Modrinth says there were too many.
async fn patiently<T, F: Future<Output = Result<T>>>(ask: impl Fn() -> F) -> Result<T> {
    for _ in 0..WAITS {
        match ask().await {
            Err(Error::RateLimited) => tokio::time::sleep(WAIT).await,
            outcome => return outcome,
        }
    }
    ask().await
}

fn slug(entry: &Entry) -> Option<String> {
    match &entry.place {
        Place::CurseForge { slug, .. } => slug.clone(),
        Place::Modrinth { .. } => None,
    }
}

async fn version_of(
    api: &Api,
    entry: &Entry,
    same_slug: Option<&Project>,
    minecraft: &str,
    loader: Loader,
) -> Result<Option<Version>> {
    if let Place::Modrinth { version } = &entry.place {
        return match api.version(version).await {
            Err(e) if e.is_not_found() => Ok(None),
            other => other.map(Some),
        };
    }
    let Some(name) = &entry.name else {
        return Ok(None);
    };
    let kind = kind(entry.folder());
    let same = same_slug.filter(|p| p.project_type == kind && same_name(&p.title, name));
    let project = match same {
        Some(project) => Some(project.id.clone()),
        None => search(api, name, entry.author.as_deref(), kind, minecraft).await?,
    };
    let Some(project) = project else {
        return Ok(None);
    };
    if kind == "mod" {
        return api
            .best_version(&project, minecraft, loader.accepted_tags())
            .await;
    }
    let url = api.modrinth(&format!("/project/{project}/version"));
    let query = [("game_versions", json!([minecraft]).to_string())];
    let mut all: Vec<Version> = api.get(url, &query).await?;
    all.retain(|v| v.game_versions.iter().any(|g| g == minecraft));
    // Dates are ISO 8601 in UTC, so they sort correctly as text.
    all.sort_by_key(|v| (v.version_type == "release", v.date_published.clone()));
    Ok(all.pop())
}

/// Two projects can have the same name, so the author has to be the same too.
async fn search(
    api: &Api,
    name: &str,
    author: Option<&str>,
    kind: &str,
    minecraft: &str,
) -> Result<Option<String>> {
    let Some(author) = author else {
        return Ok(None);
    };
    let facets = json!([
        [format!("project_type:{kind}")],
        [format!("versions:{minecraft}")]
    ]);
    let query = [
        ("query", name.to_owned()),
        ("facets", facets.to_string()),
        ("limit", "10".to_owned()),
    ];
    let page: SearchPage = api.get(api.modrinth("/search"), &query).await?;
    let mut hits = page.hits.into_iter();
    let hit = hits.find(|h| same_name(&h.title, name) && same_name(&h.author, author));
    Ok(hit.map(|h| h.project_id))
}

fn kind(folder: &str) -> &'static str {
    match folder {
        "resourcepacks" => "resourcepack",
        "shaderpacks" => "shader",
        "datapacks" => "datapack",
        _ => "mod",
    }
}

fn folder(entry: &Entry, project: Option<&Project>) -> &'static str {
    if matches!(entry.place, Place::CurseForge { .. }) {
        return entry.folder();
    }
    match project.map(|p| p.project_type.as_str()) {
        Some("resourcepack") => "resourcepacks",
        Some("shader") => "shaderpacks",
        _ => "mods",
    }
}

/// Whether two names mean the same. The same mod is often called `Cloth Config API`
/// on one site and `Cloth Config API (Fabric/Forge)` on the other.
pub fn same_name(a: &str, b: &str) -> bool {
    let (a, b) = (simple(a), simple(b));
    !a.is_empty() && a == b
}

fn simple(name: &str) -> String {
    let mut depth = 0;
    let bare: String = name
        .chars()
        .filter(|c| {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => {
                    depth -= 1;
                    return false;
                }
                _ => {}
            }
            depth <= 0
        })
        .collect();
    let bare = if bare.trim().is_empty() { name } else { &bare };
    let bare = bare.replace(['\'', '’'], "").to_lowercase();
    let mut words: Vec<&str> = bare
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    while words.len() > 1
        && matches!(
            words[words.len() - 1],
            "fabric" | "forge" | "neoforge" | "quilt"
        )
    {
        words.pop();
    }
    words.concat()
}

fn to_file(version: &Version, project: Option<&Project>, folder: &str) -> Result<PackFile> {
    let title = project.map_or(version.project_id.clone(), |p| p.title.clone());
    let file = version
        .main_file()
        .ok_or_else(|| Error::msg(format!("{title} has no file to download")))?;
    let path = format!("{folder}/{}", safe_file_name(&file.filename)?);
    safe_relative(&path)?;
    Ok(PackFile {
        path,
        title,
        version_number: Some(version.version_number.clone()),
        project_id: Some(version.project_id.clone()),
        version_id: Some(version.id.clone()),
        icon_url: project.and_then(|p| p.icon_url.clone()),
        url: file.url.clone(),
        sha1: file.hashes.sha1.clone(),
        sha512: file.hashes.sha512.to_lowercase(),
        size: file.size,
        automatic: false,
        pinned: false,
        dependencies: version.dependencies.clone(),
    })
}

fn missing(entry: &Entry) -> Missing {
    let (project, file) = match entry.place {
        Place::CurseForge { project, file, .. } => (project, file),
        Place::Modrinth { .. } => (None, None),
    };
    Missing {
        name: entry.name.clone(),
        page: entry.page(),
        folder: entry.folder().to_owned(),
        project,
        file,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_when_names_mean_the_same() {
        for (a, b) in [
            ("Just Enough Items (JEI)", "Just Enough Items"),
            (
                "Cloth Config API (Fabric/Forge/NeoForge)",
                "Cloth Config API",
            ),
            (
                "Roughly Enough Items Fabric/Forge (REI)",
                "Roughly Enough Items (REI)",
            ),
            ("Biomes O' Plenty", "Biomes O’ Plenty"),
            ("[EMF] Entity Model Features", "Entity Model Features"),
            ("Fabric API", "fabric api"),
        ] {
            assert!(same_name(a, b), "{a} / {b}");
        }
        for (a, b) in [
            ("Fabric API", "Forge API"),
            ("Sodium", "Sodium Extra"),
            ("Create", "Create: Steam 'n' Rails"),
            ("???", "!!!"),
        ] {
            assert!(!same_name(a, b), "{a} / {b}");
        }
    }
}
