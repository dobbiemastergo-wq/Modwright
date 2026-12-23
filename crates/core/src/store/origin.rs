//! Remembers where a pack came from and which files it had then. Updating the
//! whole pack later needs both, to tell the player's own changes from the pack's.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use walkdir::WalkDir;

use crate::{Result, api::hash_file};

/// Records are never changed. A backup's `pack.json` can therefore keep pointing
/// at the one it had, and going back to that backup needs nothing extra.
const RECORDS: &str = "origins";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Source {
    /// Ids on Modrinth.
    Modrinth { project: String, version: String },
    /// A share code.
    Code { code: String },
    /// A pack file. By its hash it can be recognised if it is also on Modrinth.
    File { name: String, sha512: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    pub source: Source,
    /// The id of the list of files that the pack had when it was installed.
    pub record: String,
}

/// Paths in the game folder, with forward slashes, and the SHA-512 of each file.
pub(super) type Record = BTreeMap<String, String>;

impl Origin {
    /// Saves which files a pack has right after it was installed. `folder` is the
    /// pack's folder.
    pub(super) async fn save(folder: &Path, source: Source) -> Result<Self> {
        let folder = folder.to_owned();
        tokio::task::spawn_blocking(move || {
            let files = files_in(&folder.join("files"))?;
            Self::save_files(&folder, source, &files)
        })
        .await
        .map_err(io::Error::from)?
    }

    pub(super) fn save_files(folder: &Path, source: Source, files: &Record) -> Result<Self> {
        let record = Uuid::new_v4().to_string();
        fs::create_dir_all(folder.join(RECORDS))?;
        fs::write(file_of(folder, &record), serde_json::to_vec(files)?)?;
        Ok(Self { source, record })
    }

    /// Nothing if the list is gone, such as in a pack that was copied by hand.
    pub(super) fn files(&self, folder: &Path) -> Option<Record> {
        Uuid::try_parse(&self.record).ok()?;
        let text = fs::read(file_of(folder, &self.record)).ok()?;
        serde_json::from_slice(&text).ok()
    }
}

/// For a copy of a pack, which can then still follow the same modpack.
pub(super) fn copy_records(from: &Path, to: &Path) -> Result<()> {
    let from = from.join(RECORDS);
    if from.is_dir() {
        fs::create_dir_all(to.join(RECORDS))?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            fs::copy(entry.path(), to.join(RECORDS).join(entry.file_name()))?;
        }
    }
    Ok(())
}

fn file_of(folder: &Path, record: &str) -> PathBuf {
    folder.join(RECORDS).join(format!("{record}.json"))
}

fn files_in(game: &Path) -> Result<Record> {
    let mut files = Record::new();
    for entry in WalkDir::new(game) {
        let entry = entry.map_err(io::Error::from)?;
        let Ok(relative) = entry.path().strip_prefix(game) else {
            continue;
        };
        if entry.file_type().is_file() {
            let path = relative.to_string_lossy().replace('\\', "/");
            files.insert(path, hash_file(entry.path())?.1);
        }
    }
    Ok(files)
}
