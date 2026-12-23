//! The kinds of files that a player can add to a pack.

use serde::{Deserialize, Serialize};

use crate::{Loader, PackFile};

/// At the end of the name of a file that is switched off. The game skips such
/// files, and other launchers use the same ending.
pub const OFF: &str = ".disabled";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Mod,
    ResourcePack,
    Shader,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Mod, Kind::ResourcePack, Kind::Shader];

    /// Where the game looks for these files.
    pub fn folder(self) -> &'static str {
        match self {
            Kind::Mod => "mods",
            Kind::ResourcePack => "resourcepacks",
            Kind::Shader => "shaderpacks",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Mod => "mod",
            Kind::ResourcePack => "resource pack",
            Kind::Shader => "shader",
        }
    }

    /// What Modrinth calls it.
    pub fn project_type(self) -> &'static str {
        match self {
            Kind::Mod => "mod",
            Kind::ResourcePack => "resourcepack",
            Kind::Shader => "shader",
        }
    }

    /// Modrinth tags of the versions that work with this mod loader.
    pub fn accepted_tags(self, loader: Loader) -> &'static [&'static str] {
        match self {
            Kind::Mod => loader.accepted_tags(),
            Kind::ResourcePack => &["minecraft"],
            // Oculus runs the same shaders. Others are for mods Modrinth doesn't have.
            Kind::Shader => &["iris"],
        }
    }

    pub fn from_project_type(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.project_type() == name)
    }

    /// Nothing for other files, such as data packs.
    pub fn of(file: &PackFile) -> Option<Self> {
        let (folder, _) = file.path.split_once('/')?;
        Self::ALL.into_iter().find(|k| k.folder() == folder)
    }
}

impl PackFile {
    pub fn is_on(&self) -> bool {
        !self.path.ends_with(OFF)
    }

    /// Whether the game loads this file as a mod.
    pub fn is_active_mod(&self) -> bool {
        self.is_on() && Kind::of(self) == Some(Kind::Mod)
    }
}
