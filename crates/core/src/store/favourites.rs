//! The mods, resource packs and shaders that the player likes, whatever pack they
//! are in.

use std::path::PathBuf;

use super::{
    Store,
    settings::{read, write},
};
use crate::{Item, Result};

/// Next to the folder of all packs.
const FAVOURITES: &str = "favourites.json";

impl Store {
    fn favourites_file(&self) -> PathBuf {
        self.defaults_file().with_file_name(FAVOURITES)
    }

    /// The newest last.
    pub fn favourites(&self) -> Result<Vec<Item>> {
        Ok(read(&self.favourites_file())?.unwrap_or_default())
    }

    /// Adds a favourite or takes it away, and gives the new list.
    pub fn set_favourite(&self, item: Item, on: bool) -> Result<Vec<Item>> {
        let mut all = self.favourites()?;
        all.retain(|other| other.project_id != item.project_id);
        if on {
            all.push(item);
        }
        write(&self.favourites_file(), &serde_json::to_vec(&all)?)?;
        Ok(all)
    }
}
