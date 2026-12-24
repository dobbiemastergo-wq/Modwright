//! What the page of a mod, resource pack or shader shows. The texts are written by
//! its author, so the interface must not trust them.

use futures_util::future::join;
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
    pub published: String,
    pub updated: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub license: Option<PageLicense>,
    /// The id of the group that it belongs to.
    #[serde(default, rename(deserialize = "organization"), skip_serializing)]
    organization_id: Option<String>,
    #[serde(default, skip_deserializing)]
    pub organization: Option<Organization>,
    /// The people who make it, the owner first.
    #[serde(default)]
    pub members: Vec<Member>,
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
    #[serde(default, rename(deserialize = "donation_urls"))]
    pub donations: Vec<Donation>,
}

/// Where players can give money to the author.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Donation {
    /// Such as `ko-fi`, or `other`.
    pub id: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageLicense {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub role: String,
    pub avatar_url: Option<String>,
}

/// A group of people who make things together.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Organization {
    pub id: String,
    pub name: String,
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Picture {
    /// A small version.
    pub url: String,
    #[serde(default)]
    pub raw_url: Option<String>,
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
        let members = self.members(project);
        let (page, members) = join(self.get::<ProjectPage>(url, &[]), members).await;
        let mut page = page?;
        // The page is still useful without them.
        page.members = members.unwrap_or_default();
        if let Some(id) = &page.organization_id {
            let url = format!("{}/organization/{id}", self.endpoints.modrinth_v3);
            page.organization = self.get(url, &[]).await.ok();
        }
        page.gallery.sort_by_key(|p| p.ordering);
        Ok(page)
    }

    async fn members(&self, project: &str) -> Result<Vec<Member>> {
        #[derive(Deserialize)]
        struct Entry {
            user: User,
            role: String,
            #[serde(default)]
            is_owner: bool,
            #[serde(default)]
            ordering: i64,
        }
        #[derive(Deserialize)]
        struct User {
            id: String,
            username: String,
            avatar_url: Option<String>,
        }
        let url = self.modrinth(&format!("/project/{project}/members"));
        let mut all: Vec<Entry> = self.get(url, &[]).await?;
        all.sort_by_key(|m| (!m.is_owner, m.ordering));
        let member = |m: Entry| Member {
            id: m.user.id,
            name: m.user.username,
            role: m.role,
            avatar_url: m.user.avatar_url,
        };
        Ok(all.into_iter().map(member).collect())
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
