//! Everything Modwright does that isn't user interface: storing packs, finding
//! and downloading mods, and reading and writing `.mrpack` files.

mod api;
mod error;
mod game;
mod handoff;
mod model;
mod modpacks;
mod modrinth_app;
mod mrpack;
mod paths;
mod resolve;
mod store;

pub use api::{Api, Endpoints, Project, SearchHit, SearchPage, Version};
pub use error::{Error, Result};
pub use game::{playing, stop};
pub use handoff::{Launcher, open_launcher};
pub use model::{Dependency, DependencyKind, Loader, Pack, PackFile};
pub use modrinth_app::{AppPack, ModrinthApp};
pub use store::{AddOutcome, PackList, Store};

/// Called with (files finished, files in total) while downloads run.
pub type Progress<'a> = &'a (dyn Fn(usize, usize) + Send + Sync);
