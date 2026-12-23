//! Quilt works like Fabric and runs most Fabric mods, but has its own version
//! of Fabric API for Minecraft versions before 26.1.

use serde::Deserialize;

use crate::{Api, Loader, Pack, Result, Version};

const FABRIC_API: &str = "P7dR8mSH";
/// Quilted Fabric API, which contains Fabric API. A pack can't have both.
const QUILTED_FABRIC_API: &str = "qvIfYCYJ";

impl Api {
    pub(crate) async fn quilt_version(&self, minecraft: &str) -> Result<Option<String>> {
        #[derive(Deserialize)]
        struct Entry {
            loader: Build,
        }
        #[derive(Deserialize)]
        struct Build {
            version: String,
        }
        let url = format!("{}/versions/loader/{minecraft}", self.endpoints.quilt);
        match self.get::<Vec<Entry>>(url, &[]).await {
            Ok(builds) => Ok(newest(builds.into_iter().map(|b| b.loader.version))),
            Err(error) if error.is_not_found() => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// The version file the official launcher needs to start Quilt.
    pub(crate) async fn quilt_profile(
        &self,
        minecraft: &str,
        loader: &str,
    ) -> Result<serde_json::Value> {
        let url = format!(
            "{}/versions/loader/{minecraft}/{loader}/profile/json",
            self.endpoints.quilt
        );
        self.get(url, &[]).await
    }
}

/// The newest full release, or the newest beta if there is no full release.
/// Quilt's server lists versions in no particular order.
fn newest(versions: impl Iterator<Item = String>) -> Option<String> {
    versions.max_by_key(|version| {
        let numbers = version.split(|c: char| !c.is_ascii_digit());
        let numbers: Vec<u32> = numbers.filter_map(|n| n.parse().ok()).collect();
        (!version.contains('-'), numbers)
    })
}

/// Whether having one of these projects in a pack means the other isn't needed.
pub fn same_mod(loader: Loader, a: &str, b: &str) -> bool {
    let fabric_api = |id| [FABRIC_API, QUILTED_FABRIC_API].contains(&id);
    a == b || (loader == Loader::Quilt && fabric_api(a) && fabric_api(b))
}

/// What a Quilt pack should get when a mod needs Fabric API.
pub async fn replacement(api: &Api, pack: &Pack, project: &str) -> Result<Option<Version>> {
    if pack.loader != Loader::Quilt || project != FABRIC_API {
        return Ok(None);
    }
    api.best_version(QUILTED_FABRIC_API, &pack.minecraft, pack.loader)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_newest_release_from_an_unordered_list() {
        let pick = |all: &[&str]| newest(all.iter().map(|v| (*v).to_owned()));
        let all = [
            "0.9.0",
            "0.30.0-beta.2",
            "0.29.2",
            "0.29.10",
            "0.4.2+build.132",
        ];
        assert_eq!(pick(&all).as_deref(), Some("0.29.10"));
        let betas = ["0.30.0-beta.2", "0.30.0-beta.10"];
        assert_eq!(pick(&betas).as_deref(), Some("0.30.0-beta.10"));
        assert_eq!(pick(&[]), None);
    }
}
