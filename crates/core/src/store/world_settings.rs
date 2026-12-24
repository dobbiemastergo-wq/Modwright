//! Changing what a world says about itself: its name, difficulty and rules, and
//! whether commands are allowed.

use std::path::Path;

use serde::Deserialize;

use super::{
    Store,
    backups::copy,
    world_details::{DIFFICULTIES, part_file},
};
use crate::{
    Error, Result,
    nbt::{self, Nbt, Raw},
};

const MAX_NAME: usize = 100;

/// Only what has to change.
#[derive(Debug, Default, Deserialize)]
pub struct WorldChanges {
    pub name: Option<String>,
    /// Such as `Hard`.
    pub difficulty: Option<String>,
    /// Whether commands are allowed.
    pub cheats: Option<bool>,
    #[serde(default)]
    pub rules: Vec<RuleChange>,
}

#[derive(Debug, Deserialize)]
pub struct RuleChange {
    /// What the game calls it.
    pub id: String,
    /// `true`, `false` or a number.
    pub value: String,
}

impl Store {
    /// The world as it was becomes a backup.
    pub fn change_world_settings(
        &self,
        id: &str,
        world: &str,
        changes: &WorldChanges,
    ) -> Result<()> {
        let why = ("Before changing the world's settings", false);
        self.change_world(id, world, why, |from, to| {
            copy(from, to)?;
            apply(to, changes)
        })
    }
}

fn unreadable() -> Error {
    Error::msg(
        "Part of this world is damaged, so its settings can't be changed. Go back to a backup first.",
    )
}

fn apply(world: &Path, changes: &WorldChanges) -> Result<()> {
    let file = world.join("level.dat");
    let mut data = nbt::unzipped(&file).ok_or_else(unreadable)?;
    let read = Nbt::parse(&data).ok_or_else(unreadable)?;
    let level = read.get("Data").ok_or_else(unreadable)?;
    let mut set = |path: &[&str], value: Raw| -> Result<()> {
        data = nbt::put(&data, path, Some(&value)).ok_or_else(unreadable)?;
        Ok(())
    };

    if let Some(name) = &changes.name {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::msg("Give the world a name"));
        }
        let name: String = name.chars().take(MAX_NAME).collect();
        set(&["Data", "LevelName"], Raw::text(&name))?;
    }
    // Since Minecraft 26.1.
    let new = level.get("difficulty_settings");
    if let Some(difficulty) = &changes.difficulty {
        if level.is_true("hardcore") || new.is_some_and(|d| d.is_true("hardcore")) {
            return Err(Error::msg("A hardcore world is always hard"));
        }
        let number = DIFFICULTIES.iter().position(|d| d == difficulty);
        let number = number.ok_or_else(|| Error::msg("That isn't a difficulty"))?;
        if new.is_some() {
            let path = ["Data", "difficulty_settings", "difficulty"];
            set(&path, Raw::text(&difficulty.to_lowercase()))?;
        } else {
            set(&["Data", "Difficulty"], Raw::byte(number as u8))?;
        }
    }
    if let Some(allowed) = changes.cheats {
        set(&["Data", "allowCommands"], Raw::yes_or_no(allowed))?;
    }

    let place = ["GameRules", "game_rules"];
    let place = place.into_iter().find(|name| level.get(name).is_some());
    if let Some(place) = place {
        for rule in &changes.rules {
            data = with_rule(&data, &["Data", place, &rule.id], &rule.value)?;
        }
    } else if !changes.rules.is_empty() {
        let file = part_file(world, "game_rules");
        let mut data = nbt::unzipped(&file).ok_or_else(unreadable)?;
        for rule in &changes.rules {
            data = with_rule(&data, &["data", &rule.id], &rule.value)?;
        }
        nbt::write_zipped(&file, &data)?;
    }
    nbt::write_zipped(&file, &data)
}

/// Only rules that are there can change, and only to a value of the same kind. The
/// game would forget all of them if one made no sense to it.
fn with_rule(data: &[u8], path: &[&str], value: &str) -> Result<Vec<u8>> {
    let id = path.last().copied().unwrap_or_default();
    let odd = || Error::msg(format!("{value:?} doesn't fit the rule {id}"));
    let now = nbt::raw(data, path).ok_or_else(|| Error::msg("This world has no such rule"))?;
    let yes_or_no = || value.parse::<bool>().map_err(|_| odd());
    let number = || {
        let number = value.parse::<i32>().map_err(|_| odd())?;
        let (least, most) = limits(id);
        let fits = (least..=most).contains(&number);
        let range = format!("{id} has to be a number from {least} to {most}");
        fits.then_some(number).ok_or_else(|| Error::msg(range))
    };
    let raw = if now == Raw::text("true") || now == Raw::text("false") {
        Raw::text(&yes_or_no()?.to_string())
    } else if now.is_text() {
        Raw::text(&number()?.to_string())
    } else if now.is_int() {
        Raw::int(number()?)
    } else if now.is_byte() {
        Raw::yes_or_no(yes_or_no()?)
    } else {
        return Err(odd());
    };
    nbt::put(data, path, Some(&raw)).ok_or_else(unreadable)
}

fn limits(id: &str) -> (i32, i32) {
    match id.rsplit(':').next().unwrap_or(id) {
        "snowAccumulationHeight" | "max_snow_accumulation_height" => (0, 8),
        "minecartMaxSpeed" | "max_minecart_speed" => (1, 1000),
        "fire_spread_radius_around_player" => (-1, i32::MAX),
        _ => (0, i32::MAX),
    }
}
