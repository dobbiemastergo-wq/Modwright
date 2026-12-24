//! What the list of a pack's files shows besides the files themselves.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{
    ModGroup, Schematic, Store, mod_groups, read_pack, resource_packs, schematics,
    since::{self, key},
};
use crate::Result;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Contents {
    /// Paths of the resource packs that the game uses. The first one wins.
    pub in_use: Vec<String>,
    pub groups: Vec<ModGroup>,
    /// When files were added, by their path, in seconds since 1970. Nothing for
    /// those that may always have been there.
    pub added: BTreeMap<String, i64>,
    /// Nothing if the pack has no mod for them.
    pub schematics: Option<Vec<Schematic>>,
}

impl Store {
    pub fn contents(&self, id: &str) -> Result<Contents> {
        let folder = self.folder(id)?;
        let (pack, game) = (read_pack(&folder)?, folder.join("files"));
        let since = since::read(&folder);
        let added = pack.files.iter().filter_map(|file| {
            let time = since.get(&key(file)).copied()?;
            (time > 0).then(|| (file.path.clone(), time))
        });
        Ok(Contents {
            in_use: resource_packs::in_use(&game, &pack)?,
            groups: mod_groups::groups(&folder, &pack),
            added: added.collect(),
            schematics: schematics::list(&game, &pack),
        })
    }
}
