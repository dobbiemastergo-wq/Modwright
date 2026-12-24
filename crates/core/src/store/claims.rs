//! Holding on to one pack during a long change, so that everything else in the
//! app can go on in the meantime.

use std::{
    collections::HashSet,
    ops::Deref,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use super::Store;
use crate::{Error, Result};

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
        if !self.claims.with(|all| all.insert(id.to_owned())) {
            return Err(busy());
        }
        Ok(Claimed(Self {
            held: Some(id.to_owned()),
            ..self.clone()
        }))
    }

    /// The pack's folder, unless something else is busy with the pack.
    pub(super) fn free(&self, id: &str) -> Result<PathBuf> {
        let folder = self.folder(id)?;
        if self.held.as_deref() != Some(id) && self.claims.with(|all| all.contains(id)) {
            return Err(busy());
        }
        Ok(folder)
    }

    /// Fails while something is busy with the pack.
    pub fn check_free(&self, id: &str) -> Result<()> {
        self.free(id).map(drop)
    }
}

fn busy() -> Error {
    Error::msg(
        "Something else is still busy with this pack. Wait until it's done, or cancel it under Downloads.",
    )
}
