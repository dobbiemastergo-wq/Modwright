//! Reads zips that come from other people. Nothing in them is trusted: files
//! can't end up outside the pack's folder, and a small zip can't fill the disk.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};

use sha2::{Digest, Sha512};
use zip::ZipArchive;

use crate::{Error, Result, halt, paths::safe_relative};

const MAX_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MAX_FILES: usize = 100_000;
const MAX_TEXT_BYTES: u64 = 32 * 1024 * 1024;

pub struct Archive {
    zip: ZipArchive<File>,
    /// Every name in the zip, in its order, with forward slashes.
    names: Vec<String>,
    /// How much may still be unpacked.
    left: u64,
    /// Each file that was unpacked, with its SHA-512.
    unpacked: Option<Vec<(String, String)>>,
}

impl Archive {
    pub fn open(path: &Path) -> Result<Self> {
        let mut zip = ZipArchive::new(File::open(path)?)?;
        if zip.len() > MAX_FILES {
            return Err(too_large());
        }
        let mut names = Vec::with_capacity(zip.len());
        for i in 0..zip.len() {
            names.push(zip.by_index_raw(i)?.name()?.replace('\\', "/"));
        }
        Ok(Self {
            zip,
            names,
            left: MAX_BYTES,
            unpacked: None,
        })
    }

    /// Keeps track of what it unpacks from now on, so that it doesn't have to be read
    /// again to know its hash.
    pub fn remember(&mut self) {
        self.unpacked = Some(Vec::new());
    }

    /// Paths in the game folder with their SHA-512, in the order they were written.
    pub fn unpacked(&self) -> &[(String, String)] {
        self.unpacked.as_deref().unwrap_or_default()
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The folder in the zip that has this file: the top (an empty text) or, when
    /// someone zipped the folder around it, one level down (`Folder/`).
    pub fn folder_with(&self, file: &str) -> Option<String> {
        let folders = self.names.iter().filter_map(|n| n.strip_suffix(file));
        folders
            .filter(|f| f.is_empty() || (f.ends_with('/') && f.matches('/').count() == 1))
            .min_by_key(|f| f.len())
            .map(str::to_owned)
    }

    /// Reads a small file, such as a list of mods. Nothing if it isn't there.
    pub fn read(&mut self, name: &str) -> Result<Option<Vec<u8>>> {
        let Some(index) = self.names.iter().position(|n| n == name) else {
            return Ok(None);
        };
        let mut data = Vec::new();
        let entry = self.zip.by_index(index)?;
        entry.take(MAX_TEXT_BYTES + 1).read_to_end(&mut data)?;
        if data.len() as u64 > MAX_TEXT_BYTES {
            return Err(too_large());
        }
        Ok(Some(data))
    }

    /// Unpacks every file that `place` gives a path in the game folder.
    pub fn unpack(&mut self, game: &Path, place: impl Fn(&str) -> Option<String>) -> Result<()> {
        for (i, name) in self.names.iter().enumerate() {
            halt::check()?;
            if name.ends_with('/') {
                continue;
            }
            let Some(inner) = place(name) else {
                continue;
            };
            let entry = self.zip.by_index(i)?;
            if entry.is_symlink() {
                continue;
            }
            let inner = safe_relative(&inner)?;
            let target = game.join(&inner);
            fs::create_dir_all(target.parent().unwrap_or(game))?;
            let mut entry = entry.take(self.left + 1);
            let mut out = File::create(target)?;
            let written = if let Some(unpacked) = &mut self.unpacked {
                let mut out = Hashing(out, Sha512::new());
                let written = io::copy(&mut entry, &mut out)?;
                let path = inner.to_string_lossy().replace('\\', "/");
                unpacked.push((path, hex::encode(out.1.finalize())));
                written
            } else {
                io::copy(&mut entry, &mut out)?
            };
            self.left = self.left.checked_sub(written).ok_or_else(too_large)?;
        }
        Ok(())
    }

    /// Unpacks one folder of the zip into the game folder.
    pub fn unpack_folder(&mut self, folder: &str, game: &Path) -> Result<()> {
        self.unpack(game, |name| {
            let inner = name.strip_prefix(folder)?;
            (!inner.is_empty()).then(|| inner.to_owned())
        })
    }
}

/// A file that is hashed while it is written.
struct Hashing(File, Sha512);

impl Write for Hashing {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let written = self.0.write(data)?;
        self.1.update(&data[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

fn too_large() -> Error {
    Error::msg("This is too large to unpack")
}
