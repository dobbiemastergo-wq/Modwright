//! Holding on to one pack during a long change, so that everything else in the
//! app can go on in the meantime.

use std::{
    collections::HashSet,
    ops::Deref,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use super::Store;
use crate::{Error, Result, halt::WorkFolder};

/// Stands for every pack there is, and those that would be made.
const ALL: &str = "all";

/// Ids of the packs that are held, shared by every copy of a store.
#[derive(Clone, Default)]
pub(super) struct Claims(Arc<Mutex<HashSet<String>>>);

impl Claims {
    fn with<T>(&self, action: impl FnOnce(&mut HashSet<String>) -> T) -> T {
        // Nothing can go wrong halfway a change of this set.
        action(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// A store that may change one pack while others may not. They can again once
/// this is dropped.
pub struct Claimed(Store);

impl Deref for Claimed {
    type Target = Store;

    fn deref(&self) -> &Store {
        &self.0
    }
}

impl Drop for Claimed {
    fn drop(&mut self) {
        if let Some(id) = &self.0.held {
            self.0.claims.with(|all| all.remove(id));
        }
    }
}

impl Store {
    /// Takes hold of a pack for a long change.
    pub fn claim(&self, id: &str) -> Result<Claimed> {
        self.free(id)?;
        let claim = |all: &mut HashSet<String>| !all.contains(ALL) && all.insert(id.to_owned());
        if !self.claims.with(claim) {
            return Err(busy());
        }
        Ok(Claimed(Self {
            held: Some(id.to_owned()),
            ..self.clone()
        }))
    }

    /// Takes hold of every pack, so that none can be changed or made.
    pub fn claim_all(&self) -> Result<Claimed> {
        let busy = || {
            Error::msg(
                "Something is still busy with your packs. Wait until it's done, or cancel it under Downloads.",
            )
        };
        self.claims.with(|all| {
            if !all.is_empty() || self.has_unfinished() {
                return Err(busy());
            }
            all.insert(ALL.to_owned());
            Ok(())
        })?;
        Ok(Claimed(Self {
            held: Some(ALL.to_owned()),
            ..self.clone()
        }))
    }

    pub(crate) fn has_all(&self) -> bool {
        self.held.as_deref() == Some(ALL)
    }

    /// Makes a work folder, unless someone has hold of every pack.
    pub(super) fn work_folder(&self, path: PathBuf) -> Result<WorkFolder> {
        // Together, so that `claim_all` sees the folder or this sees that claim.
        self.claims.with(|all| {
            if all.contains(ALL) {
                return Err(moving());
            }
            WorkFolder::new(path)
        })
    }

    /// The pack's folder, unless something else is busy with the pack.
    pub(super) fn free(&self, id: &str) -> Result<PathBuf> {
        let folder = self.folder(id)?;
        let held = self.held.as_deref();
        self.claims.with(|all| {
            if held != Some(ALL) && all.contains(ALL) {
                return Err(moving());
            }
            if held != Some(id) && all.contains(id) {
                return Err(busy());
            }
            Ok(())
        })?;
        Ok(folder)
    }

    /// Fails while something is busy with the pack.
    pub fn check_free(&self, id: &str) -> Result<()> {
        self.free(id).map(drop)
    }
}

fn moving() -> Error {
    Error::msg("Your packs are being moved to another folder. Wait until that's done.")
}

fn busy() -> Error {
    Error::msg(
        "Something else is still busy with this pack. Wait until it's done, or cancel it under Downloads.",
    )
}
