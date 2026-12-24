//! The player's list of friends, which is one for the whole app.

use std::path::PathBuf;

use modwright_core::{Friend, FriendList, Players, Result};
use tauri::State;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::App;

pub struct Friends {
    list: Mutex<FriendList>,
    players: Players,
}

impl Friends {
    pub fn open(file: PathBuf) -> Result<Self> {
        Ok(Self {
            list: Mutex::new(FriendList::at(file)),
            players: Players::new()?,
        })
    }

    pub async fn all(&self) -> Result<Vec<Friend>> {
        self.list.lock().await.all()
    }
}

#[tauri::command]
pub async fn list_friends(friends: State<'_, Friends>) -> Result<Vec<Friend>> {
    friends.all().await
}

/// Adds someone by their Minecraft name.
#[tauri::command]
pub async fn add_friend(
    app: App<'_>,
    friends: State<'_, Friends>,
    name: String,
) -> Result<Vec<Friend>> {
    let friend = friends.players.find(&name).await?;
    let all = friends.list.lock().await.add(friend)?;
    app.store.lock().await.update_friends(&all)?;
    Ok(all)
}

#[tauri::command]
pub async fn remove_friend(
    app: App<'_>,
    friends: State<'_, Friends>,
    uuid: Uuid,
) -> Result<Vec<Friend>> {
    let all = friends.list.lock().await.remove(uuid)?;
    app.store.lock().await.update_friends(&all)?;
    Ok(all)
}
