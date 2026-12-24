//! The map of what a project needs, what those need in turn, and what it can work
//! together with.

use std::collections::{HashMap, HashSet};

use futures_util::{StreamExt, TryStreamExt, stream};
use serde::Serialize;

use crate::{
    Api, Dependency, DependencyKind, Kind, Pack, PackFile, Result, Version,
    loaders::quilt::same_mod,
    resolve::{Wanted, pick},
    store::SHADER_MODS,
};

/// Real mods need far less. This keeps a strange one from asking for ever.
const MAX_PROJECTS: usize = 80;
const PARALLEL: usize = 6;

/// The project itself is the first of `projects`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DependencyMap {
    pub projects: Vec<Related>,
    pub links: Vec<Link>,
    /// Names of files that it needs and that aren't on Modrinth.
    pub elsewhere: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Related {
    pub id: String,
    pub title: String,
    pub icon_url: Option<String>,
    /// Nothing for what can't be added to a pack, such as a data pack.
    pub kind: Option<Kind>,
    /// Whether there is a version for this pack. Only looked up for what is needed
    /// or optional.
    pub available: bool,
}

/// One project says something about another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Link {
    pub from: String,
    pub to: String,
    pub kind: DependencyKind,
}

impl Api {
    /// What a project needs in this pack. For what is in the pack already, that
    /// goes by the version it has there. Everything needed is followed all the way,
    /// also for what is optional for the project itself.
    pub async fn dependency_map(
        &self,
        pack: &Pack,
        project: &str,
        kind: Kind,
    ) -> Result<DependencyMap> {
        let mut found: Vec<String> = vec![project.to_owned()];
        let mut without = HashSet::new();
        let mut links: Vec<Link> = Vec::new();
        let mut elsewhere = Vec::new();
        let mut level = vec![Step {
            is_first: true,
            by: None,
            wanted: Wanted::new(kind, project),
        }];
        while !level.is_empty() {
            let looks = level.into_iter().map(|step| self.look(pack, step));
            let looks: Vec<Look> = stream::iter(looks).buffered(PARALLEL).try_collect().await?;
            level = Vec::new();
            for look in looks {
                let Some(id) = look.project else {
                    continue;
                };
                if let Some((from, kind)) = look.by {
                    // Two that point at each other would otherwise be drawn twice.
                    let link = Link {
                        from,
                        to: id.clone(),
                        kind,
                    };
                    if link.from != link.to && !links.contains(&link) {
                        links.push(link);
                    }
                    if found.contains(&id) {
                        continue;
                    }
                    if found.len() >= MAX_PROJECTS {
                        links.pop();
                        continue;
                    }
                    found.push(id.clone());
                }
                let Some(dependencies) = look.dependencies else {
                    without.insert(id);
                    continue;
                };
                for dep in dependencies {
                    let follow = dep.kind == DependencyKind::Required
                        || (look.is_first && dep.kind == DependencyKind::Optional);
                    if !follow && !look.is_first {
                        continue;
                    }
                    if dep.project_id.is_none() && dep.version_id.is_none() {
                        if dep.kind == DependencyKind::Required {
                            elsewhere.extend(dep.file_name);
                        }
                        continue;
                    }
                    level.push(Step {
                        is_first: false,
                        wanted: Wanted::needed(&dep, &id, look.kind),
                        by: Some((id.clone(), dep.kind)),
                    });
                }
            }
        }

        let mut projects = self.projects(&found).await?;
        let related = |id: &String| {
            let known = projects.remove(id);
            Related {
                id: id.clone(),
                available: known.is_some() && !without.contains(id),
                kind: known
                    .as_ref()
                    .and_then(|p| Kind::from_project_type(&p.project_type)),
                icon_url: known.as_ref().and_then(|p| p.icon_url.clone()),
                title: known.map_or("No longer on Modrinth".into(), |p| p.title),
            }
        };
        Ok(DependencyMap {
            projects: found.iter().map(related).collect(),
            links,
            elsewhere,
        })
    }

    /// Finds out which project it is, and what the version for the pack says.
    async fn look(&self, pack: &Pack, step: Step) -> Result<Look> {
        let Step {
            is_first,
            by,
            wanted,
        } = step;
        let link = by.as_ref().map(|(_, kind)| kind);
        let look = |project, kind, dependencies| Look {
            is_first,
            by: by.clone(),
            project,
            kind,
            dependencies,
        };
        let same = |f: &&PackFile| {
            let ids = wanted.project.as_deref().zip(f.project_id.as_deref());
            ids.is_some_and(|(a, b)| same_mod(pack.loader, a, b))
        };
        if let Some(file) = pack.files.iter().find(same)
            && file.version_id.is_some()
        {
            let kind = Kind::of(file).unwrap_or(Kind::Mod);
            let mut dependencies = file.dependencies.clone();
            if is_first && kind == Kind::Shader {
                dependencies.extend(self.shader_needs(pack).await?);
            }
            return Ok(look(file.project_id.clone(), kind, Some(dependencies)));
        }
        if matches!(
            link,
            Some(DependencyKind::Incompatible | DependencyKind::Embedded | DependencyKind::Unknown)
        ) {
            let project = match (&wanted.project, &wanted.version) {
                (None, Some(version)) => self.known_version(version).await?.map(|v| v.project_id),
                (project, _) => project.clone(),
            };
            return Ok(look(project, Kind::Mod, Some(Vec::new())));
        }
        match pick(self, pack, &wanted).await {
            Ok((Some(version), kind)) => {
                let mut dependencies = version.dependencies;
                if is_first && kind == Kind::Shader {
                    dependencies.extend(self.shader_needs(pack).await?);
                }
                Ok(look(Some(version.project_id), kind, Some(dependencies)))
            }
            Ok((None, kind)) => Ok(look(wanted.project.clone(), kind, None)),
            Err(error) if error.is_not_found() => Ok(look(wanted.project.clone(), Kind::Mod, None)),
            Err(error) => Err(error),
        }
    }

    async fn known_version(&self, id: &str) -> Result<Option<Version>> {
        match self.version(id).await {
            Err(error) if error.is_not_found() => Ok(None),
            version => version.map(Some),
        }
    }

    /// Shaders don't say that they need a shader mod.
    async fn shader_needs(&self, pack: &Pack) -> Result<Option<Dependency>> {
        let needs = |project: &str| Dependency {
            project_id: Some(project.to_owned()),
            version_id: None,
            file_name: None,
            kind: DependencyKind::Required,
        };
        let is_there = |id: &str| {
            let mut ids = pack.files.iter().filter_map(|f| f.project_id.as_deref());
            ids.any(|other| other == id)
        };
        if let Some((id, _)) = SHADER_MODS.iter().find(|(id, _)| is_there(id)) {
            return Ok(Some(needs(id)));
        }
        let tags = Kind::Mod.accepted_tags(pack.loader);
        for (id, _) in SHADER_MODS {
            if self
                .best_version(id, &pack.minecraft, tags)
                .await?
                .is_some()
            {
                return Ok(Some(needs(id)));
            }
        }
        Ok(None)
    }

    /// The project that a web address on Modrinth is about, if it can be added to a
    /// pack. `name` is the last part of the address.
    pub async fn find_project(&self, name: &str) -> Result<Option<Related>> {
        let found: HashMap<_, _> = self.projects(&[name.to_owned()]).await?;
        let found = found.into_values().next();
        Ok(found.and_then(|p| {
            let kind = Kind::from_project_type(&p.project_type)?;
            Some(Related {
                id: p.id,
                title: p.title,
                icon_url: p.icon_url,
                kind: Some(kind),
                available: true,
            })
        }))
    }
}

struct Step {
    is_first: bool,
    by: Option<(String, DependencyKind)>,
    wanted: Wanted,
}

struct Look {
    is_first: bool,
    by: Option<(String, DependencyKind)>,
    project: Option<String>,
    kind: Kind,
    /// Nothing when there is no version for the pack.
    dependencies: Option<Vec<Dependency>>,
}
