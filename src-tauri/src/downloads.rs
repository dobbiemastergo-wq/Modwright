//! Work that shows up in the download list. The window keeps the list. This side
//! can stop the work, and keeps it from holding up the rest of the app.
//!
//! The window knows each piece of work by the channel it reports its steps to.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use modwright_core::{Claimed, Error, Result, Stop, Store};
use tauri::ipc::Channel;
use tokio::sync::Notify;

use crate::{App, Step};

#[derive(Default)]
struct Work {
    stop: Stop,
    stopped: Notify,
}

#[derive(Default)]
pub struct Downloads(Mutex<HashMap<u32, Arc<Work>>>);

/// Work that is on the list until this is dropped.
struct Listed<'a> {
    downloads: &'a Downloads,
    channel: u32,
    work: Arc<Work>,
}

impl Drop for Listed<'_> {
    fn drop(&mut self) {
        self.downloads.with(|all| all.remove(&self.channel));
    }
}

impl Downloads {
    fn with<T>(&self, action: impl FnOnce(&mut HashMap<u32, Arc<Work>>) -> T) -> T {
        action(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The stop can arrive before the work itself does, so either of them may be
    /// the one that makes the entry.
    fn entry(&self, channel: u32) -> Arc<Work> {
        self.with(|all| all.entry(channel).or_default().clone())
    }

    fn list(&self, channel: u32) -> Listed<'_> {
        Listed {
            downloads: self,
            channel,
            work: self.entry(channel),
        }
    }

    fn stop(&self, channel: u32) {
        let work = self.entry(channel);
        work.stop.stop();
        work.stopped.notify_one();
    }

    /// Runs work that waits a lot, such as downloads. Stopping drops it, and that
    /// has to undo whatever it did.
    pub async fn run<T>(
        &self,
        channel: &Channel<Step>,
        work: impl Future<Output = Result<T>>,
    ) -> Result<T> {
        self.run_as(channel.id(), work).await
    }

    async fn run_as<T>(&self, channel: u32, work: impl Future<Output = Result<T>>) -> Result<T> {
        let listed = self.list(channel);
        tokio::select! {
            biased;
            () = listed.work.stopped.notified() => Err(Error::Stopped),
            result = work => result,
        }
    }

    /// Runs a change to a pack that doesn't wait, such as an update with its
    /// backup. Only returns once a stopped change is undone.
    pub async fn change<T: Send + 'static>(
        &self,
        channel: &Channel<Step>,
        store: Claimed,
        work: impl FnOnce(&Store) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let listed = self.list(channel.id());
        let stop = listed.work.stop.clone();
        tauri::async_runtime::spawn_blocking(move || stop.during(|| work(&store)))
            .await
            .map_err(|e| Error::msg(format!("Something went wrong in the app itself: {e}")))?
    }
}

/// Stops the work that reports to this channel.
#[tauri::command]
pub async fn stop_download(app: App<'_>, channel: u32) -> Result<()> {
    app.downloads.stop(channel);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_only_the_chosen_work() {
        tauri::async_runtime::block_on(async {
            let downloads = Downloads::default();
            let forever = || std::future::pending::<Result<()>>();
            let (one, two, ()) = tokio::join!(
                downloads.run_as(1, forever()),
                downloads.run_as(2, async {
                    tokio::task::yield_now().await;
                    Ok(2)
                }),
                async { downloads.stop(1) },
            );
            assert!(matches!(one, Err(Error::Stopped)));
            assert_eq!(two.unwrap(), 2);
            assert!(downloads.with(|all| all.is_empty()));
        });
    }

    #[test]
    fn stops_work_that_arrives_after_its_stop() {
        tauri::async_runtime::block_on(async {
            let downloads = Downloads::default();
            downloads.stop(1);
            let result = downloads.run_as(1, async { Ok(()) }).await;
            assert!(matches!(result, Err(Error::Stopped)));
        });
    }
}
