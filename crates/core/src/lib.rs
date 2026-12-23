//! Everything Modwright does that isn't user interface: storing packs and
//! skins, finding and downloading mods, updating them safely, and reading and
//! writing `.mrpack` files.

mod api;
mod crash;
mod error;
mod game;
mod handoff;
mod jar;
mod level;
mod loaders;
mod model;
mod modpacks;
mod modrinth_app;
mod mrpack;
mod paths;
mod players;
mod privacy;
mod resolve;
mod rules;
mod skins;
mod store;
mod versions;

pub use api::{Api, Endpoints, Project, SearchHit, SearchPage, Version};
pub use error::{Error, Result};
pub use game::{playing, stop};
pub use handoff::{Launcher, open_launcher};
pub use model::{Dependency, DependencyKind, Loader, Pack, PackFile};
pub use modrinth_app::{AppPack, ModrinthApp};
pub use players::{Players, WornSkin};
pub use skins::{Arms, Skin, SkinList, SkinStore};
pub use store::{
    AddOutcome, Applied, Change, LastRun, LogFile, LogKind, LogText, PackList, PlayTime, Risk,
    RunState, Screenshot, Snapshot, Store, Suspect, Unchecked, Update, UpdateReport, WorldBackup,
    WorldInfo,
};

/// Called with (files finished, files in total) while downloads run.
pub type Progress<'a> = &'a (dyn Fn(usize, usize) + Send + Sync);
