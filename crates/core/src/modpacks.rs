//! Finding modpacks on Modrinth.

use crate::{
    Api, Filter, Loader, Result, SearchPage, Version,
    api::{PAGE_SIZE, VersionFile},
};

impl Api {
    /// Searches modpacks for any Minecraft version, or for one.
    pub async fn search_modpacks(
        &self,
        text: &str,
        minecraft: Option<&str>,
        offset: u32,
    ) -> Result<SearchPage> {
        let all = Filter::default();
        self.search_modpacks_with(text, minecraft, &all, offset)
            .await
    }

    pub async fn search_modpacks_with(
        &self,
        text: &str,
        minecraft: Option<&str>,
        filter: &Filter,
        offset: u32,
    ) -> Result<SearchPage> {
        let loaders = Loader::ALL.map(|l| format!("categories:{}", l.name().to_lowercase()));
        let mut facets = vec![vec!["project_type:modpack".to_owned()], loaders.to_vec()];
        facets.extend(minecraft.map(|v| vec![format!("versions:{v}")]));
        facets.extend(filter.facets());
        // Without a search text, show what most players use first.
        let index = if let Some(sort) = filter.sort {
            sort.index()
        } else if text.trim().is_empty() {
            "downloads"
        } else {
            "relevance"
        };
        self.get(
            self.modrinth("/search"),
            &[
                ("query", text.to_owned()),
                ("facets", serde_json::to_string(&facets)?),
                ("index", index.to_owned()),
                ("offset", offset.to_string()),
                ("limit", PAGE_SIZE.to_string()),
            ],
        )
        .await
    }

    /// The newest full release of a modpack, or its newest test version if there
    /// is no full release.
    pub async fn best_modpack_version(
        &self,
        project: &str,
        minecraft: Option<&str>,
    ) -> Result<Option<Version>> {
        let mut query = Vec::new();
        if let Some(version) = minecraft {
            query.push(("game_versions", serde_json::to_string(&[version])?));
        }
        let versions: Vec<Version> = self
            .get(
                self.modrinth(&format!("/project/{project}/version")),
                &query,
            )
            .await?;
        Ok(versions
            .into_iter()
            .filter(|v| pack_file(v).is_some())
            .filter(|v| minecraft.is_none_or(|m| v.game_versions.iter().any(|g| g == m)))
            // Dates are ISO 8601 in UTC, so they sort correctly as text.
            .max_by_key(|v| (v.version_type == "release", v.date_published.clone())))
    }
}

/// The `.mrpack` file of a modpack version. Authors can attach other files too.
pub fn pack_file(version: &Version) -> Option<&VersionFile> {
    let is_pack = |f: &&VersionFile| f.filename.to_lowercase().ends_with(".mrpack");
    let packs = || version.files.iter().filter(is_pack);
    packs().find(|f| f.primary).or_else(|| packs().next())
}
