use std::time::Duration;

use futures_util::future::join_all;
use tokio::time::timeout;

use crate::{Api, Error, Loader};

/// A slow server shouldn't keep the player from making a pack.
const PATIENCE: Duration = Duration::from_secs(8);

impl Api {
    /// The mod loaders that exist for a Minecraft version. One whose server gives
    /// no answer is in the list too, because it may well exist.
    pub async fn available_loaders(&self, minecraft: &str) -> Vec<Loader> {
        let checks = Loader::ALL.map(|loader| async move {
            let found = timeout(PATIENCE, self.loader_version(loader, minecraft)).await;
            (!matches!(found, Ok(Err(Error::Message(_))))).then_some(loader)
        });
        join_all(checks).await.into_iter().flatten().collect()
    }
}
