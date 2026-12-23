use std::collections::VecDeque;

use crate::{
    Api, Dependency, DependencyKind, Error, Pack, PackFile, Result, Version, loaders::quilt,
    paths::safe_file_name,
};

pub struct Plan {
    pub files: Vec<PackFile>,
    pub notes: Vec<String>,
}

pub struct Wanted {
    pub project: Option<String>,
    pub version: Option<String>,
    pub needed_by: Option<String>,
}

/// Works out everything that has to be downloaded to add one mod to a pack,
/// including the mods it needs. Fails if the result would contain mods that
/// say they don't work together.
pub async fn plan_add(api: &Api, pack: &Pack, project_id: &str) -> Result<Plan> {
    if installed(pack, project_id) {
        return Err(Error::msg("This mod is already in the pack"));
    }
    let wanted = Wanted {
        project: Some(project_id.to_owned()),
        version: None,
        needed_by: None,
    };
    let plan = plan_all(api, pack, vec![wanted]).await?;
    if let Some((a, b)) = find_clash(&pack.files, &plan.files) {
        return Err(Error::msg(format!(
            "{a} says it doesn't work with {b}, so nothing was added"
        )));
    }
    Ok(plan)
}

/// Picks a file for each wanted mod that isn't in the pack yet, and for
/// everything those need in turn.
pub async fn plan_all(api: &Api, pack: &Pack, wanted: Vec<Wanted>) -> Result<Plan> {
    let mut queue = VecDeque::from(wanted);
    let mut chosen: Vec<(Version, bool)> = Vec::new();
    let mut notes = Vec::new();

    while let Some(wanted) = queue.pop_front() {
        let have = |id: &str| {
            let mut all = chosen.iter().map(|(v, _)| v.project_id.as_str());
            installed(pack, id) || all.any(|other| quilt::same_mod(pack.loader, id, other))
        };
        if wanted.project.as_deref().is_some_and(have) {
            continue;
        }
        let mut picked = pick_version(api, pack, &wanted).await?;
        if picked.is_none() && wanted.needed_by.is_some() {
            picked = quilt::fallback(api, pack, wanted.project.as_deref()).await?;
        }
        let Some(mut version) = picked else {
            return Err(no_version(api, pack, &wanted).await);
        };
        if wanted.needed_by.is_some()
            && let Some(better) = quilt::replacement(api, pack, &version.project_id).await?
        {
            version = better;
        }
        if have(&version.project_id) {
            continue;
        }
        for dep in required(&version.dependencies) {
            if dep.project_id.is_none() && dep.version_id.is_none() {
                let what = dep.file_name.as_deref().unwrap_or("another file");
                notes.push(format!("It also needs {what}, which isn't on Modrinth."));
                continue;
            }
            queue.push_back(Wanted {
                project: dep.project_id.clone(),
                version: dep.version_id.clone(),
                needed_by: Some(version.project_id.clone()),
            });
        }
        chosen.push((version, wanted.needed_by.is_some()));
    }

    let ids: Vec<String> = chosen.iter().map(|(v, _)| v.project_id.clone()).collect();
    let projects = api.projects(&ids).await?;
    let mut files = Vec::new();
    for (version, automatic) in chosen {
        let project = projects.get(&version.project_id);
        let title = project.map_or(version.project_id.clone(), |p| p.title.clone());
        let file = version
            .main_file()
            .ok_or_else(|| Error::msg(format!("{title} has no file to download")))?;
        files.push(PackFile {
            path: format!("mods/{}", safe_file_name(&file.filename)?),
            title,
            version_number: Some(version.version_number.clone()),
            project_id: Some(version.project_id.clone()),
            version_id: Some(version.id.clone()),
            icon_url: project.and_then(|p| p.icon_url.clone()),
            url: file.url.clone(),
            sha1: file.hashes.sha1.clone(),
            sha512: file.hashes.sha512.clone(),
            size: file.size,
            automatic,
            dependencies: version.dependencies.clone(),
        });
    }
    Ok(Plan { files, notes })
}

fn installed(pack: &Pack, project: &str) -> bool {
    pack.files
        .iter()
        .filter_map(|f| f.project_id.as_deref())
        .any(|other| quilt::same_mod(pack.loader, project, other))
}

pub fn required(deps: &[Dependency]) -> impl Iterator<Item = &Dependency> {
    deps.iter().filter(|d| d.kind == DependencyKind::Required)
}

async fn pick_version(api: &Api, pack: &Pack, wanted: &Wanted) -> Result<Option<Version>> {
    let mut project = wanted.project.clone();
    if let Some(id) = &wanted.version {
        let exact = api.version(id).await?;
        if exact.runs_on(&pack.minecraft, pack.loader) {
            return Ok(Some(exact));
        }
        // Authors sometimes point at the version for another Minecraft version.
        project = Some(exact.project_id);
    }
    match project {
        Some(project) => {
            api.best_version(&project, &pack.minecraft, pack.loader)
                .await
        }
        None => Ok(None),
    }
}

async fn no_version(api: &Api, pack: &Pack, wanted: &Wanted) -> Error {
    let ids: Vec<String> = [&wanted.project, &wanted.needed_by]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    let names = api.projects(&ids).await.unwrap_or_default();
    let name = |id: &Option<String>| {
        id.as_ref()
            .and_then(|id| names.get(id))
            .map_or("a required mod".to_owned(), |p| p.title.clone())
    };
    let target = format!("{} {}", pack.loader.name(), pack.minecraft);
    Error::msg(match &wanted.needed_by {
        None => format!("There is no version of this mod for {target}"),
        Some(_) => format!(
            "{} needs {}, which has no version for {target}",
            name(&wanted.needed_by),
            name(&wanted.project)
        ),
    })
}

/// Finds two mods where one is marked as incompatible with the other. Pairs that
/// were already in the pack are the player's business and are left alone.
fn find_clash(existing: &[PackFile], new: &[PackFile]) -> Option<(String, String)> {
    let rejects = |a: &PackFile, b: &PackFile| {
        rejects(
            &a.dependencies,
            b.version_id.as_ref(),
            b.project_id.as_ref(),
        )
    };
    for n in new {
        for other in existing.iter().chain(new) {
            for (a, b) in [(n, other), (other, n)] {
                if a.path != b.path && rejects(a, b) {
                    return Some((a.title.clone(), b.title.clone()));
                }
            }
        }
    }
    None
}

/// Whether these dependencies mark a version of a project as incompatible.
pub fn rejects(deps: &[Dependency], version: Option<&String>, project: Option<&String>) -> bool {
    deps.iter().any(|d| {
        d.kind == DependencyKind::Incompatible
            && match (&d.version_id, &d.project_id) {
                (Some(id), _) => version == Some(id),
                (None, Some(id)) => project == Some(id),
                (None, None) => false,
            }
    })
}
