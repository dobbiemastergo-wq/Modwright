use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use serde::Serialize;

use super::{Store, discard};
use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Screenshot {
    pub name: String,
    /// Seconds since 1970.
    pub taken: u64,
}

/// A screenshot, with the pack it was taken in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackScreenshot {
    pub pack: String,
    #[serde(flatten)]
    pub screenshot: Screenshot,
}

impl Store {
    /// The screenshots of every pack together, newest first.
    pub fn all_screenshots(&self) -> Result<Vec<PackScreenshot>> {
        let mut all = Vec::new();
        for pack in self.list()?.packs {
            let shots = self.screenshots(&pack.id)?.into_iter();
            all.extend(shots.map(|screenshot| PackScreenshot {
                pack: pack.id.clone(),
                screenshot,
            }));
        }
        all.sort_by_key(|s| std::cmp::Reverse(s.screenshot.taken));
        Ok(all)
    }

    /// Newest first.
    pub fn screenshots(&self, id: &str) -> Result<Vec<Screenshot>> {
        let mut all = Vec::new();
        for (name, path) in files_in(&self.game_folder(id)?.join("screenshots"))? {
            let ending = path.extension().unwrap_or_default().to_ascii_lowercase();
            if ending == "png" || ending == "jpg" {
                all.push(Screenshot {
                    name,
                    taken: changed(&path),
                });
            }
        }
        all.sort_by(|a, b| (b.taken, &b.name).cmp(&(a.taken, &a.name)));
        Ok(all)
    }

    /// Only names from the list are accepted, which keeps paths out of here.
    pub fn screenshot(&self, id: &str, name: &str) -> Result<PathBuf> {
        if !self.screenshots(id)?.iter().any(|s| s.name == name) {
            return Err(Error::msg("That screenshot no longer exists"));
        }
        Ok(self.game_folder(id)?.join("screenshots").join(name))
    }

    /// Moves a screenshot to the Recycle Bin.
    pub fn delete_screenshot(&self, id: &str, name: &str) -> Result<()> {
        discard(&self.screenshot(id, name)?)
    }
}

/// The files in a folder, which doesn't have to exist.
pub(super) fn files_in(folder: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut files = Vec::new();
    if folder.is_dir() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                let name = entry.file_name().to_string_lossy().into_owned();
                files.push((name, entry.path()));
            }
        }
    }
    Ok(files)
}

/// When a file was last changed, in seconds since 1970.
pub(super) fn changed(path: &Path) -> u64 {
    let time = fs::metadata(path).and_then(|m| m.modified()).ok();
    let since = time.and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |t| t.as_secs())
}
