//! Packs as an ordinary zip. Its top is the game folder itself, with every mod in
//! it, so it can be unzipped and used without Packyard. What else Packyard knows
//! about the pack is in a folder of its own, and comes back on import.
//!
//! These files come from strangers too. That is why the options for Java and its
//! program aren't in them: with those, a pack could run anything it likes. Names
//! and addresses of mods aren't taken from them either, but looked up again.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::{
    Origin, Source, Store,
    importing::Imported,
    origin::Record,
    settings::{COVER, Cover, ICON, PICTURE, SETTINGS, image_kind, read, read_bytes, write},
};
use crate::{
    Api, Error, Loader, MemoryAdvice, Pack, PackSettings, Result, Window, archive::Archive,
    content::list_rest, extras::ABOUT_FOLDER, mrpack::write_zip, paths::safe_relative,
};

/// The text that says what the pack is.
pub(super) const ABOUT: &str = "packyard/pack.json";
/// Goes up when an older Packyard would get a newer file wrong.
const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
struct About {
    format: u32,
    name: String,
    version: String,
    minecraft: String,
    loader: Loader,
    loader_version: String,
    /// Paths of the files that were added because another mod needs them.
    #[serde(default)]
    automatic: HashSet<String>,
    /// Paths of the files that the player doesn't want to be updated.
    #[serde(default)]
    pinned: HashSet<String>,
    /// These two are like in [`PackSettings`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    memory: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    window: Option<Window>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cover: Option<Cover>,
    /// The modpack that this pack follows, and the files that one had.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    follows: Option<(Source, Record)>,
}

/// Only to see if the rest can be read.
#[derive(Deserialize)]
struct Format {
    format: u32,
}

impl Store {
    /// Makes an ordinary zip. Returns the names of files that aren't in it because
    /// the pack doesn't have them.
    pub fn export_zip(
        &self,
        id: &str,
        extras: Option<&[String]>,
        to: &Path,
    ) -> Result<Vec<String>> {
        let (pack, game, extras) = self.parts(id, extras)?;
        let folder = self.folder(id)?;
        let own: PackSettings = read(&folder.join(SETTINGS))?.unwrap_or_default();
        let paths = |wanted: fn(&crate::PackFile) -> bool| {
            let files = pack.files.iter().filter(|f| wanted(f));
            files.map(|f| f.path.clone()).collect()
        };
        let follows = pack.origin.as_ref();
        let about = About {
            format: FORMAT,
            name: pack.name.clone(),
            version: pack.version.clone(),
            minecraft: pack.minecraft.clone(),
            loader: pack.loader,
            loader_version: pack.loader_version.clone(),
            automatic: paths(|f| f.automatic),
            pinned: paths(|f| f.pinned),
            memory: own.memory.flatten(),
            window: own.window.flatten(),
            cover: read(&folder.join(COVER))?,
            follows: follows.and_then(|o| Some((o.source.clone(), o.files(&folder)?))),
        };
        let picture = |name| -> Result<_> {
            let bytes = read_bytes(&folder.join(name))?;
            Ok(bytes.map(|bytes| (format!("{ABOUT_FOLDER}/{name}"), bytes)))
        };
        let pictures = [picture(PICTURE)?, picture(ICON)?];
        let mut texts = vec![(ABOUT, serde_json::to_vec_pretty(&about)?)];
        let pictures = pictures.iter().flatten();
        texts.extend(pictures.map(|(name, bytes)| (name.as_str(), bytes.clone())));

        let mut left_out = Vec::new();
        for file in &pack.files {
            if !game.join(safe_relative(&file.path)?).is_file() {
                left_out.push(file.title.clone());
            }
        }
        let missing = self.missing(id)?.into_iter();
        left_out.extend(missing.map(|m| m.name.unwrap_or(m.page)));
        write_zip(&texts, "", &game, &extras, |_| true, to)?;
        Ok(left_out)
    }
}

/// Fills the empty pack folder. `root` is where the pack is in the zip.
pub(super) async fn unpack(
    api: &Api,
    zip: &mut Archive,
    root: &str,
    folder: &Path,
    id: String,
) -> Result<Imported> {
    let text = zip.read(&format!("{root}{ABOUT}"))?.unwrap_or_default();
    if serde_json::from_slice::<Format>(&text)?.format > FORMAT {
        return Err(Error::msg(
            "This pack was made by a newer Packyard. Update Packyard and try again.",
        ));
    }
    let about: About = serde_json::from_slice(&text)?;
    let game: PathBuf = folder.join("files");
    let beside = format!("{ABOUT_FOLDER}/");
    zip.unpack(&game, |path| {
        let inner = path.strip_prefix(root)?;
        (!inner.is_empty() && !inner.starts_with(&beside)).then(|| inner.to_owned())
    })?;

    let mut files = Vec::new();
    list_rest(api, &mut files, &game, about.loader).await?;
    for file in &mut files {
        file.automatic = about.automatic.contains(&file.path);
        file.pinned = about.pinned.contains(&file.path);
    }
    let origin = match about.follows {
        Some((source, mut record)) => {
            record.retain(|path, _| safe_relative(path).is_ok());
            Some(Origin::save_files(folder, source, &record)?)
        }
        None => None,
    };

    let mut own = PackSettings {
        // More than this PC has would keep the game from starting.
        memory: about
            .memory
            .filter(|gb| *gb <= MemoryAdvice::for_this_pc().most)
            .map(Some),
        window: about.window.map(Some),
        ..PackSettings::default()
    };
    if own.check().is_err() {
        own = PackSettings::default();
    }
    let mut looks = false;
    for name in [PICTURE, ICON] {
        let bytes = zip.read(&format!("{root}{beside}{name}"))?;
        if let Some(bytes) = bytes.filter(|b| image_kind(b) == Some(name)) {
            write(&folder.join(name), &bytes)?;
            looks = true;
        }
    }
    if let Some(cover) = about.cover {
        write(&folder.join(COVER), &serde_json::to_vec(&cover)?)?;
        looks = true;
    }
    if looks || own != PackSettings::default() {
        write(&folder.join(SETTINGS), &serde_json::to_vec(&own)?)?;
    }

    Ok(Imported {
        pack: Pack {
            id,
            name: about.name,
            version: about.version,
            minecraft: about.minecraft,
            loader: about.loader,
            loader_version: about.loader_version,
            files,
            origin,
        },
        missing: Vec::new(),
        note: None,
    })
}
