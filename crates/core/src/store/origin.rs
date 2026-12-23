//! Remembers where a pack came from and which files it had then. Updating the
//! whole pack later needs both, to tell the player's own changes from the pack's.

use std::{collections::BTreeMap, fs, io, path::Path};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use walkdir::WalkDir;

use crate::{Error, Result, api::hash_file};

/// Records are never changed. A backup's `pack.json` can therefore keep pointing
/// at the one it had, and going back to that backup needs nothing extra.
const RECORDS: &str = "origins";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Source {
    /// Ids on Modrinth.
    Modrinth { project: String, version: String },
    /// A Modwright code.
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
type Record = BTreeMap<String, String>;

impl Origin {
    /// Saves which files a pack has right after it was installed. `folder` is the
    /// pack's folder.
    pub(super) async fn save(folder: &Path, source: Source) -> Result<Self> {
        let record = Uuid::new_v4().to_string();
        let (folder, id) = (folder.to_owned(), record.clone());
        tokio::task::spawn_blocking(move || {
            let files = files_in(&folder.join("files"))?;
            fs::create_dir_all(folder.join(RECORDS))?;
            fs::write(
                folder.join(RECORDS).join(format!("{id}.json")),
                serde_json::to_vec(&files)?,
            )?;
            Ok::<_, Error>(())
        })
        .await
        .map_err(io::Error::from)??;
        Ok(Self { source, record })
    }

    /// Gives a copy of the pack its own copy of the record.
    pub(super) fn copy(&self, from: &Path, to: &Path) -> Result<()> {
        let record = Path::new(RECORDS).join(format!("{}.json", self.record));
        if from.join(&record).is_file() {
            fs::create_dir_all(to.join(RECORDS))?;
            fs::copy(from.join(&record), to.join(&record))?;
        }
        Ok(())
    }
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
