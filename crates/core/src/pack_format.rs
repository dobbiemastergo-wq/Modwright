//! Whether a resource pack says that it is made for a version of Minecraft. The game
//! drops packs that aren't, unless its settings say that the player wants them anyway.

use std::{fs::File, io::Read, path::Path};

use serde_json::Value;
use zip::ZipArchive;

const MAX_BYTES: u64 = 1024 * 1024;
/// The first format with which a pack can say that it fits more of them.
const RANGES: u64 = 18;
/// The first format with a lowest and highest one.
const LIMITS: u64 = 65;
/// Of the newest Minecraft in the list below.
const NEWEST: u64 = 104;

/// Nothing for a version that isn't known, which is most likely newer.
fn of_game(minecraft: &str) -> Option<u64> {
    let mut parts = minecraft.split('.').map(|n| n.parse::<u32>().ok());
    let (major, minor) = (parts.next()??, parts.next()??);
    let patch = parts.next().flatten().unwrap_or(0);
    Some(match (major, minor, patch) {
        (1, 0..=8, _) => 1,
        (1, 9 | 10, _) => 2,
        (1, 11 | 12, _) => 3,
        (1, 13 | 14, _) => 4,
        (1, 15, _) | (1, 16, 0 | 1) => 5,
        (1, 16, _) => 6,
        (1, 17, _) => 7,
        (1, 18, _) => 8,
        (1, 19, 0..=2) => 9,
        (1, 19, 3) => 12,
        (1, 19, _) => 13,
        (1, 20, 0 | 1) => 15,
        (1, 20, 2) => 18,
        (1, 20, 3 | 4) => 22,
        (1, 20, _) => 32,
        (1, 21, 0 | 1) => 34,
        (1, 21, 2 | 3) => 42,
        (1, 21, 4) => 46,
        (1, 21, 5) => 55,
        (1, 21, 6) => 63,
        (1, 21, 7 | 8) => 64,
        (1, 21, 9 | 10) => 69,
        (1, 21, 11) => 75,
        (26, 1, _) => 84,
        (26, 2, _) => 88,
        (26, 3, _) => 97,
        (26, 4, _) => NEWEST,
        _ => return None,
    })
}

/// Nothing if the pack doesn't say what it is for.
pub fn fits(pack: &Path, minecraft: &str) -> Option<bool> {
    let mut zip = ZipArchive::new(File::open(pack).ok()?).ok()?;
    let mut text = String::new();
    let about = zip.by_name("pack.mcmeta").ok()?;
    about.take(MAX_BYTES).read_to_string(&mut text).ok()?;
    let about: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let game = of_game(minecraft);
    let (low, high) = formats(about.get("pack")?, game.unwrap_or(NEWEST))?;
    Some(match game {
        Some(game) => (low..=high).contains(&game),
        None => high >= NEWEST,
    })
}

/// The lowest and highest format of a pack, the way that this game reads it.
fn formats(pack: &Value, game: u64) -> Option<(u64, u64)> {
    // Newer ones can be a list with a second number, for small changes.
    let number = |value: &Value| value.as_u64().or_else(|| value.get(0)?.as_u64());
    let named = |of: &Value, low, high| Some((number(of.get(low)?)?, number(of.get(high)?)?));
    if game >= LIMITS
        && let Some(both) = named(pack, "min_format", "max_format")
    {
        return Some(both);
    }
    let own = pack.get("pack_format").and_then(Value::as_u64);
    if game >= RANGES
        && let Some(range) = pack.get("supported_formats")
    {
        let both = match range {
            Value::Number(one) => one.as_u64().map(|n| (n, n)),
            Value::Array(two) => two
                .first()
                .and_then(Value::as_u64)
                .zip(two.get(1).and_then(Value::as_u64)),
            _ => named(range, "min_inclusive", "max_inclusive"),
        };
        // The game ignores a range that is the wrong way round, or that leaves out
        // the pack's own format. Real packs have those.
        let is_right = |(low, high): &(u64, u64)| {
            low <= high && own.is_none_or(|own| (*low..=*high).contains(&own))
        };
        if let Some(both) = both.filter(is_right) {
            return Some(both);
        }
    }
    own.map(|own| (own, own))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_what_each_game_reads() {
        let old = json!({ "pack_format": 15 });
        let range = json!({ "pack_format": 15, "supported_formats": [15, 34] });
        let named = json!({
            "pack_format": 15,
            "supported_formats": { "min_inclusive": 15, "max_inclusive": 42 },
        });
        let reversed = json!({
            "pack_format": 34,
            "supported_formats": { "min_inclusive": 34, "max_inclusive": 33 },
        });
        let elsewhere = json!({ "pack_format": 34, "supported_formats": [15, 22] });
        let new = json!({ "min_format": [69, 0], "max_format": 75 });
        for (pack, game, found) in [
            (&old, 34, Some((15, 15))),
            (&range, 34, Some((15, 34))),
            // Minecraft 1.20.1 doesn't know about ranges.
            (&range, 15, Some((15, 15))),
            (&named, 34, Some((15, 42))),
            (&reversed, 34, Some((34, 34))),
            (&elsewhere, 34, Some((34, 34))),
            (&new, 75, Some((69, 75))),
            (&new, 34, None),
        ] {
            assert_eq!(formats(pack, game), found, "{pack} in {game}");
        }
    }

    #[test]
    fn knows_the_format_of_each_game() {
        for (minecraft, format) in [
            ("1.8.9", Some(1)),
            ("1.16.1", Some(5)),
            ("1.16.5", Some(6)),
            ("1.21", Some(34)),
            ("1.21.11", Some(75)),
            ("26.1.2", Some(84)),
            ("26.4.1", Some(104)),
            ("27.1", None),
            ("1.22", None),
            ("25w31a", None),
        ] {
            assert_eq!(of_game(minecraft), format, "{minecraft}");
        }
    }
}
