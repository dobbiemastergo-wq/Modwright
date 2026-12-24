//! Playing a world with friends, through e4mc.

use super::{Store, read_pack};
use crate::{
    Error, Friend, Pack, PackFile, Result,
    friends::{self, E4MC, can_lock},
    paths::safe_relative,
};

/// What a pack still needs before its worlds can be opened for friends.
#[derive(Debug, PartialEq, Eq)]
pub enum FriendsMod {
    Ready,
    Missing,
    /// It is in the pack with this path, but switched off.
    Off(String),
}

impl Store {
    pub fn friends_mod(&self, id: &str) -> Result<FriendsMod> {
        let pack = self.get(id)?;
        Ok(match e4mc(&pack) {
            None => FriendsMod::Missing,
            Some(file) if file.is_on() => FriendsMod::Ready,
            Some(file) => FriendsMod::Off(file.path.clone()),
        })
    }

    /// Makes e4mc let only these friends in, or anyone who has the address. Fails
    /// if this e4mc can't keep others out.
    pub fn let_in(&self, id: &str, only: Option<&[Friend]>) -> Result<()> {
        let folder = self.ready(id)?;
        let pack = read_pack(&folder)?;
        let game = folder.join("files");
        let file = e4mc(&pack).ok_or_else(|| Error::msg("e4mc isn't in this pack"))?;
        if only.is_some() && !can_lock(&game.join(safe_relative(&file.path)?)) {
            return Err(Error::msg(
                "The e4mc in this pack is too old to keep others out, so the world wasn't opened. \
                 Update e4mc, or let anyone with the address join.",
            ));
        }
        friends::let_in(&game, only)
    }

    /// Changes who is let in, in every pack where only friends are. A game that is
    /// running reads it when a world is next opened.
    pub fn update_friends(&self, all: &[Friend]) -> Result<()> {
        for pack in self.list()?.packs {
            friends::update(&self.game_folder(&pack.id)?, all)?;
        }
        Ok(())
    }
}

/// The one that is on, if there are more.
fn e4mc(pack: &Pack) -> Option<&PackFile> {
    let all = pack.files.iter();
    let all = all.filter(|f| f.project_id.as_deref() == Some(E4MC));
    all.max_by_key(|f| f.is_on())
}
