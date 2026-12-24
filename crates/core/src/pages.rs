//! What the pages about modpacks and makers show, and which page a link to
//! Modrinth is about.

use std::collections::HashSet;

use reqwest::Url;
use serde::{Deserialize, Serialize};

use crate::{Api, DependencyKind, Kind, Result, Version, api::Project, modpacks::pack_file};

/// What Packyard has a page for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PageKind {
    Mod,
    ResourcePack,
    Shader,
    Modpack,
}

impl PageKind {
    fn from_project_type(name: &str) -> Option<Self> {
        if name == "modpack" {
            return Some(Self::Modpack);
        }
        Kind::from_project_type(name).map(|kind| match kind {
            Kind::Mod => Self::Mod,
            Kind::ResourcePack => Self::ResourcePack,
            Kind::Shader => Self::Shader,
        })
    }
}

/// A project that Packyard can show the page of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    pub project: String,
    pub kind: PageKind,
    pub title: String,
    pub icon_url: Option<String>,
    /// The id of the version that the link was about.
    pub version: Option<String>,
}

/// A link that the button to install something on Modrinth's website opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallLink {
    /// The name of the project in web addresses, or its id.
    Project(String),
    /// The id of a version.
    Version(String),
}

/// What such links start with, before `://`.
pub const LINKS: &str = "modrinth";

impl InstallLink {
    /// Links look like `modrinth://modpack/some-name` or `modrinth://version/id`.
    pub fn read(link: &str) -> Option<Self> {
        let url = Url::parse(link).ok().filter(|u| u.scheme() == LINKS)?;
        let mut parts = url.path_segments()?;
        let name = parts.next().filter(|name| is_name(name))?.to_owned();
        if parts.any(|part| !part.is_empty()) {
            return None;
        }
        Some(match url.host_str()? {
            "version" => Self::Version(name),
            _ => Self::Project(name),
        })
    }
}

/// Whether this can be the name or id of something on Modrinth. It becomes a part
/// of a web address, so it may not lead anywhere else.
fn is_name(name: &str) -> bool {
    let is_dots = name.chars().all(|c| c == '.');
    !is_dots
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-!@$()`.+,'".contains(c))
}

/// A version of a modpack. The newest comes first in a list.
#[derive(Debug, Clone, Serialize)]
pub struct ModpackVersion {
    pub id: String,
    pub version_number: String,
    /// `release`, `beta` or `alpha`.
    pub version_type: String,
    pub date_published: String,
    pub game_versions: Vec<String>,
    /// Modrinth's names for the mod loaders.
    pub loaders: Vec<String>,
    /// Markdown that can have HTML in it.
    pub changelog: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModpackContents {
    /// By title.
    pub items: Vec<Contained>,
    /// Names of files that aren't on Modrinth.
    pub elsewhere: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Contained {
    pub project: String,
    pub title: String,
    pub icon_url: Option<String>,
    /// Nothing for what has no page here, such as a data pack.
    pub kind: Option<PageKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MakerKind {
    User,
    /// A group of people.
    Organization,
}

/// Someone who makes things for Minecraft, and all of it that Packyard can show.
#[derive(Debug, Clone, Serialize)]
pub struct Maker {
    pub id: String,
    pub kind: MakerKind,
    pub name: String,
    /// What they say about themselves.
    pub about: String,
    pub icon_url: Option<String>,
    /// The most downloaded first.
    pub projects: Vec<Made>,
    /// How many projects only Modrinth's website can show, such as plugins.
    pub others: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Made {
    pub project_id: String,
    pub kind: PageKind,
    pub title: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
}

#[derive(Deserialize)]
struct ListedVersion {
    #[serde(flatten)]
    version: Version,
    #[serde(default)]
    changelog: Option<String>,
}

impl Api {
    /// Every version of a modpack that can be installed, newest first.
    pub async fn modpack_versions(&self, project: &str) -> Result<Vec<ModpackVersion>> {
        let url = self.modrinth(&format!("/project/{project}/version"));
        let mut all: Vec<ListedVersion> = self.get(url, &[]).await?;
        all.retain(|l| pack_file(&l.version).is_some());
        // Dates are ISO 8601 in UTC, so they sort correctly as text.
        all.sort_by(|a, b| b.version.date_published.cmp(&a.version.date_published));
        let shown = |l: ListedVersion| ModpackVersion {
            id: l.version.id,
            version_number: l.version.version_number,
            version_type: l.version.version_type,
            date_published: l.version.date_published,
            game_versions: l.version.game_versions,
            loaders: l.version.loaders,
            changelog: l.changelog.filter(|text| !text.trim().is_empty()),
        };
        Ok(all.into_iter().map(shown).collect())
    }

    /// What is in a version of a modpack, as far as Modrinth knows.
    pub async fn modpack_contents(&self, version: &str) -> Result<ModpackContents> {
        let version = self.version(version).await?;
        let (mut ids, mut seen) = (Vec::new(), HashSet::new());
        let mut elsewhere = Vec::new();
        for dep in version.dependencies {
            if dep.kind != DependencyKind::Embedded {
                continue;
            }
            match dep.project_id {
                Some(id) if seen.insert(id.clone()) => ids.push(id),
                Some(_) => {}
                None => elsewhere.extend(dep.file_name),
            }
        }
        let known = self.projects(&ids).await?;
        let mut items: Vec<Contained> = known
            .into_values()
            .map(|p| Contained {
                kind: PageKind::from_project_type(&p.project_type),
                project: p.id,
                title: p.title,
                icon_url: p.icon_url,
            })
            .collect();
        items.sort_by_key(|item| (item.title.to_lowercase(), item.project.clone()));
        elsewhere.sort_by_key(|name| name.to_lowercase());
        Ok(ModpackContents { items, elsewhere })
    }

    /// The page for a name or id. Nothing if it isn't there, or if Packyard has no
    /// page for that kind of project.
    pub async fn find_page(&self, name: &str) -> Result<Option<Found>> {
        let found = self.projects(&[name.to_owned()]).await?;
        Ok(found.into_values().next().and_then(|p| page_of(p, None)))
    }

    /// The page that a link to install something is about.
    pub async fn follow_install_link(&self, link: &InstallLink) -> Result<Option<Found>> {
        let id = match link {
            InstallLink::Project(name) => return self.find_page(name).await,
            InstallLink::Version(id) => id,
        };
        let version = match self.version(id).await {
            Err(error) if error.is_not_found() => return Ok(None),
            version => version?,
        };
        let mut found = self.projects(&[version.project_id]).await?;
        let project = found.drain().map(|(_, p)| p).next();
        Ok(project.and_then(|p| page_of(p, Some(version.id))))
    }

    /// Looks someone up by name or id, with everything they made.
    pub async fn maker(&self, kind: MakerKind, name: &str) -> Result<Maker> {
        #[derive(Deserialize)]
        struct About {
            id: String,
            #[serde(alias = "username")]
            name: Option<String>,
            #[serde(alias = "bio")]
            description: Option<String>,
            #[serde(alias = "avatar_url")]
            icon_url: Option<String>,
        }
        #[derive(Deserialize)]
        struct Listed {
            id: String,
            name: String,
            summary: String,
            #[serde(default)]
            project_types: Vec<String>,
            icon_url: Option<String>,
            downloads: u64,
        }
        if !is_name(name) {
            return Err(crate::Error::msg("That isn't the name of a maker"));
        }
        let part = match kind {
            MakerKind::User => "user",
            MakerKind::Organization => "organization",
        };
        let url = format!("{}/{part}/{name}", self.endpoints.modrinth_v3);
        let projects = format!("{url}/projects");
        let (about, all) = futures_util::try_join!(
            self.get::<About>(url, &[]),
            self.get::<Vec<Listed>>(projects, &[])
        )?;
        let total = all.len();
        let mut projects: Vec<Made> = all
            .into_iter()
            .filter_map(|p| {
                let mut kinds = p.project_types.iter();
                Some(Made {
                    kind: kinds.find_map(|t| PageKind::from_project_type(t))?,
                    project_id: p.id,
                    title: p.name,
                    description: p.summary,
                    icon_url: p.icon_url,
                    downloads: p.downloads,
                })
            })
            .collect();
        projects.sort_by_key(|p| std::cmp::Reverse(p.downloads));
        Ok(Maker {
            id: about.id,
            kind,
            name: about.name.unwrap_or_else(|| name.to_owned()),
            about: about.description.unwrap_or_default(),
            icon_url: about.icon_url,
            others: total - projects.len(),
            projects,
        })
    }
}

fn page_of(project: Project, version: Option<String>) -> Option<Found> {
    Some(Found {
        kind: PageKind::from_project_type(&project.project_type)?,
        project: project.id,
        title: project.title,
        icon_url: project.icon_url,
        version,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_links_to_install_something() {
        let project = |name: &str| Some(InstallLink::Project(name.into()));
        for (link, expected) in [
            ("modrinth://modpack/some-pack", project("some-pack")),
            ("MODRINTH://mod/AANobbMI/", project("AANobbMI")),
            ("modrinth://shader/a+b?from=site#top", project("a+b")),
            (
                "modrinth://version/TZx5yt37",
                Some(InstallLink::Version("TZx5yt37".into())),
            ),
            ("modrinth://mod/", None),
            ("modrinth://mod", None),
            ("modrinth://mod/a/b", None),
            ("modrinth://mod/a%2Fb", None),
            ("https://modrinth.com/mod/sodium", None),
            ("some-pack.mrpack", None),
        ] {
            assert_eq!(InstallLink::read(link), expected, "{link}");
        }
    }
}
