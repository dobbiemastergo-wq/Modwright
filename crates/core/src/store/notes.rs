//! What someone wrote down about a pack, such as an address or what to do next.

use std::fs;

use super::{Store, settings::write};
use crate::{Error, Result};

pub(super) const NOTES: &str = "notes.txt";
const MAX_NOTES: usize = 1000;

impl Store {
    /// Empty without notes.
    pub fn notes(&self, id: &str) -> Result<String> {
        let file = self.folder(id)?.join(NOTES);
        if !file.is_file() {
            return Ok(String::new());
        }
        Ok(fs::read_to_string(file)?)
    }

    pub fn set_notes(&self, id: &str, notes: &str) -> Result<()> {
        let file = self.folder(id)?.join(NOTES);
        if notes.chars().count() > MAX_NOTES {
            return Err(Error::msg("Those notes are too long"));
        }
        if !notes.trim().is_empty() {
            write(&file, notes.as_bytes())
        } else {
            if file.is_file() {
                fs::remove_file(file)?;
            }
            Ok(())
        }
    }
}
