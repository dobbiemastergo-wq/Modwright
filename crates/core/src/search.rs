//! How a search on Modrinth is narrowed down and sorted.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    Downloads,
    Follows,
    Newest,
    Updated,
}

impl Sort {
    /// What Modrinth calls it.
    pub(crate) fn index(self) -> &'static str {
        match self {
            Sort::Downloads => "downloads",
            Sort::Follows => "follows",
            Sort::Newest => "newest",
            Sort::Updated => "updated",
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Filter {
    /// Modrinth's names of categories. A result has one of every list.
    pub categories: Vec<Vec<String>>,
    /// Without it, the best matches come first.
    pub sort: Option<Sort>,
}

impl Filter {
    pub(crate) fn facets(&self) -> impl Iterator<Item = Vec<String>> {
        let lists = self.categories.iter().filter(|list| !list.is_empty());
        lists.map(|list| list.iter().map(|c| format!("categories:{c}")).collect())
    }
}
