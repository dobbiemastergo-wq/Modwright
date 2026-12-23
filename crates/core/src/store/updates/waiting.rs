//! Whether a pack has updates, without downloading them to see what they do.

use serde::Serialize;

use super::find_newer;
use crate::{Api, Kind, PackFile, Result, Store};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Waiting {
    /// The number of a newer version of the whole modpack.
    pub modpack: Option<String>,
    /// How many files have a newer version. Not counted for a modpack from
    /// Modrinth, because its maker chose those versions.
    pub files: usize,
}

impl Store {
    pub async fn waiting_updates(&self, api: &Api, id: &str) -> Result<Waiting> {
        if let Some(newer) = self.newer_versions(api, id).await? {
            let best = newer
                .versions
                .into_iter()
                .find(|v| Some(&v.id) == newer.best.as_ref());
            return Ok(Waiting {
                modpack: best.map(|v| v.number),
                files: 0,
            });
        }
        let pack = self.get(id)?;
        let may = |f: &&PackFile| {
            f.is_on() && !f.pinned && f.project_id.is_some() && Kind::of(f).is_some()
        };
        let files: Vec<&PackFile> = pack.files.iter().filter(may).collect();
        let newer = find_newer(api, &pack, &files).await?;
        Ok(Waiting {
            modpack: None,
            files: newer.iter().filter(|n| n.next.is_some()).count(),
        })
    }
}
