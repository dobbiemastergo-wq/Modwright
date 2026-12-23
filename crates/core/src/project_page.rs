//! What the page of a mod, resource pack or shader shows. The texts are written by
//! its author, so the interface must not trust them.

use serde::{Deserialize, Serialize};

use crate::{Api, Kind, Loader, Result, Version};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectPage {
    pub id: String,
    pub title: String,
    pub description: String,
    /// Markdown that can have HTML in it.
    pub body: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub followers: u64,
    pub updated: String,
    #[serde(default)]
    pub gallery: Vec<Picture>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub issues_url: Option<String>,
    #[serde(default)]
    pub wiki_url: Option<String>,
    #[serde(default)]
    pub discord_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Picture {
    pub url: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub ordering: i64,
}

/// A version the player can choose.
#[derive(Debug, Clone, Serialize)]
pub struct VersionChoice {
    pub id: String,
    pub version_number: String,
    /// `release`, `beta` or `alpha`.
    pub version_type: String,
    pub date_published: String,
    /// Markdown that can have HTML in it.
    pub changelog: Option<String>,
}

#[derive(Deserialize)]
struct Listed {
    #[serde(flatten)]
    version: Version,
    #[serde(default)]
    changelog: Option<String>,
}

impl Api {
    pub async fn project_page(&self, project: &str) -> Result<ProjectPage> {
        let url = self.modrinth(&format!("/project/{project}"));
        let mut page: ProjectPage = self.get(url, &[]).await?;
        page.gallery.sort_by_key(|p| p.ordering);
        Ok(page)
    }

    /// The versions of a project that work in a pack, newest first.
    pub async fn version_choices(
        &self,
        project: &str,
        kind: Kind,
        minecraft: &str,
        loader: Loader,
    ) -> Result<Vec<VersionChoice>> {
        let tags = kind.accepted_tags(loader);
        let mut all: Vec<Listed> = self.versions_for(project, minecraft, tags).await?;
        all.retain(|l| l.version.fits(minecraft, tags) && l.version.main_file().is_some());
        // Dates are ISO 8601 in UTC, so they sort correctly as text.
        all.sort_by(|a, b| b.version.date_published.cmp(&a.version.date_published));
        let choice = |l: Listed| VersionChoice {
            id: l.version.id,
            version_number: l.version.version_number,
            version_type: l.version.version_type,
            date_published: l.version.date_published,
            changelog: l.changelog.filter(|text| !text.trim().is_empty()),
        };
        Ok(all.into_iter().map(choice).collect())
    }
}
