//! Minecraft's own settings, in `options.txt`, and how to give them to a pack
//! for another version of Minecraft.
//!
//! The file says which version wrote it, as a data version. A newer game converts
//! an older file by itself, but no game can convert a newer file back. Minecraft
//! 1.13 also gave keys other names, and stops reading at a key it doesn't know.

use crate::Loader;

/// These belong to a pack or a moment, not to the player.
const NOT_SHARED: [&str; 3] = ["resourcePacks", "incompatibleResourcePacks", "lastServer"];
const VERSION: &str = "version";
/// Minecraft 1.13, the first with named keys.
const NAMED_KEYS: u32 = 1519;
/// What the game takes a file for that is older than data versions.
const OLDEST: u32 = 100;

struct Options {
    lines: Vec<(String, String)>,
    version: u32,
}

impl Options {
    /// Returns nothing if the game didn't write this, so its format isn't known.
    fn parse(text: &str) -> Option<Self> {
        let lines: Vec<(String, String)> = text
            .lines()
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| (name.to_owned(), value.trim_end().to_owned()))
            .collect();
        let find = |name| lines.iter().find(|(n, _)| n == name);
        let version = match find(VERSION) {
            Some((_, version)) => version.parse().ok()?,
            // Before Minecraft 1.9 there was no version, and keys were numbers.
            None => {
                let mut keys = lines.iter().filter(|(name, _)| is_key(name));
                let numbers = keys.next().is_some_and(|(_, v)| v.parse::<i32>().is_ok());
                numbers.then_some(OLDEST)?
            }
        };
        Some(Self { lines, version })
    }

    fn has(&self, name: &str) -> bool {
        self.lines.iter().any(|(n, _)| n == name)
    }

    fn write(self) -> String {
        let lines = self.lines.into_iter().filter(|(name, _)| name != VERSION);
        lines.fold(format!("{VERSION}:{}\n", self.version), |text, (n, v)| {
            text + &n + ":" + &v + "\n"
        })
    }
}

fn is_key(name: &str) -> bool {
    name.starts_with("key_")
}

/// Whether a file has settings that can be given to other packs.
pub(crate) fn usable(text: &str) -> bool {
    Options::parse(text).is_some()
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Shared {
    pub text: String,
    /// False when the keys couldn't come along.
    pub keys: bool,
}

/// Puts one pack's settings into those of another, which may not have any yet.
/// Returns nothing if the first aren't [`usable`].
pub(crate) fn share(
    from: &str,
    to: Option<&str>,
    minecraft: &str,
    loader: Loader,
) -> Option<Shared> {
    let mut from = Options::parse(from)?;
    let to = to.and_then(Options::parse);
    let game = to
        .as_ref()
        .map_or_else(|| data_version(minecraft), |to| to.version);
    let named = |version| version >= NAMED_KEYS;
    // The game itself converts the keys, but only for a file that is all old.
    let keys = named(from.version) == named(game) || (from.version < game && to.is_none());

    // Only these loaders understand a key together with Ctrl, Shift or Alt.
    let combinations = matches!(loader, Loader::Forge | Loader::NeoForge);
    from.lines.retain(|(name, value)| {
        !NOT_SHARED.contains(&name.as_str())
            && (!is_key(name) || (keys && (combinations || !value.contains(':'))))
    });

    let shared = match to {
        None => Options {
            version: from.version.min(game),
            ..from
        },
        // The result is an older file, so what only a newer one has can't be in it.
        Some(to) if from.version < game && keys => {
            for (name, value) in to.lines {
                let stays = is_key(&name) || NOT_SHARED.contains(&name.as_str());
                if stays && !from.has(&name) {
                    from.lines.push((name, value));
                }
            }
            from
        }
        Some(mut to) => {
            let same = from.version == to.version;
            for (name, value) in from.lines {
                if name == VERSION {
                    continue;
                }
                match to.lines.iter_mut().find(|(n, _)| *n == name) {
                    Some(line) => line.1 = value,
                    // This game may not know it.
                    None if !same && !is_key(&name) => {}
                    None => to.lines.push((name, value)),
                }
            }
            to
        }
    };
    Some(Shared {
        text: shared.write(),
        keys,
    })
}

/// The data version of the first release that this Minecraft is close to. For one
/// that isn't known, which is most likely newer, it is the highest number.
fn data_version(minecraft: &str) -> u32 {
    let mut parts = minecraft.split('.').map_while(|n| n.parse::<u32>().ok());
    let mut next = || parts.next();
    let (Some(1), minor, patch) = (next(), next(), next().unwrap_or(0)) else {
        return u32::MAX;
    };
    match (minor.unwrap_or(0), patch) {
        (0..=8, _) => OLDEST,
        (9, _) => 169,
        (10, _) => 510,
        (11, _) => 819,
        (12, _) => 1139,
        (13, _) => NAMED_KEYS,
        (14, _) => 1952,
        (15, _) => 2225,
        (16, _) => 2566,
        (17, _) => 2724,
        (18, _) => 2860,
        (19, 0..=3) => 3105,
        (19, _) => 3337,
        (20, 0..=4) => 3463,
        (20, _) => 3837,
        (21, 0 | 1) => 3953,
        (21, 2 | 3) => 4080,
        (21, 4) => 4189,
        (21, 5) => 4325,
        (21, 6..=8) => 4435,
        (21, 9 | 10) => 4554,
        (21, _) => 4671,
        _ => u32::MAX,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW: &str = "version:3955\nfov:0.5\nnewThing:1\nlastServer:a.example\nresourcePacks:[\"mine\"]\nkey_key.jump:key.keyboard.j\nkey_key.mod:key.keyboard.k:CONTROL\n";
    const OLD: &str = "version:1343\nfov:0.1\nresourcePacks:[]\nkey_key.jump:57\n";

    fn shared(from: &str, to: Option<&str>, minecraft: &str) -> (String, bool) {
        let shared = share(from, to, minecraft, Loader::Fabric).unwrap();
        (shared.text, shared.keys)
    }

    #[test]
    fn a_new_pack_gets_everything_that_is_the_players() {
        let (text, keys) = shared(NEW, None, "1.21.1");
        assert_eq!(
            text,
            "version:3953\nfov:0.5\nnewThing:1\nkey_key.jump:key.keyboard.j\n"
        );
        assert!(keys);
        let forge = share(NEW, None, "26.1", Loader::NeoForge).unwrap().text;
        assert!(forge.starts_with("version:3955\n"));
        assert!(forge.contains("key_key.mod:key.keyboard.k:CONTROL\n"));
    }

    #[test]
    fn the_game_converts_an_old_file_but_not_half_of_one() {
        let old = "version:1343\nfov:0.1\nkey_key.jump:57\n".to_owned();
        assert_eq!(shared(OLD, None, "1.21.1"), (old, true));
        let without_version = shared("fov:0.1\nkey_key.jump:57\n", None, "1.21.1");
        assert!(without_version.0.starts_with("version:100\n"));

        let (text, keys) = shared(OLD, Some(NEW), "1.21.1");
        assert!(
            text.starts_with("version:3955\nfov:0.1\n") && !keys,
            "{text}"
        );
        assert!(text.contains("key_key.jump:key.keyboard.j\n"));
        assert!(text.contains("resourcePacks:[\"mine\"]\n"));
    }

    #[test]
    fn an_older_game_gets_nothing_it_cannot_read() {
        let (text, keys) = shared(NEW, None, "1.12.2");
        assert_eq!(
            (&*text, keys),
            ("version:1139\nfov:0.5\nnewThing:1\n", false)
        );
        let (text, keys) = shared(NEW, Some(OLD), "1.12.2");
        assert_eq!(
            (&*text, keys),
            (
                "version:1343\nfov:0.5\nresourcePacks:[]\nkey_key.jump:57\n",
                false
            )
        );
        let theirs = "version:2586\nfov:0.0\nkey_key.jump:key.keyboard.space\n";
        assert_eq!(
            shared(NEW, Some(theirs), "1.16.5"),
            (
                "version:2586\nfov:0.5\nkey_key.jump:key.keyboard.j\n".into(),
                true
            )
        );
    }

    #[test]
    fn a_newer_pack_keeps_the_keys_of_its_own_mods() {
        let theirs = "version:4671\nfov:0.0\nnewest:9\nresourcePacks:[\"theirs\"]\nkey_key.theirs:key.keyboard.t\nkey_key.jump:key.keyboard.space\n";
        let (text, _) = shared(NEW, Some(theirs), "1.21.11");
        assert_eq!(
            text,
            "version:3955\nfov:0.5\nnewThing:1\nkey_key.jump:key.keyboard.j\nresourcePacks:[\"theirs\"]\nkey_key.theirs:key.keyboard.t\n"
        );
    }

    #[test]
    fn refuses_a_file_that_the_game_did_not_write() {
        for text in ["", "fov:1", "version:x\n", "key_key.jump:key.keyboard.j"] {
            assert!(!usable(text), "{text}");
        }
        // One of those in the other pack is replaced, because the game would too.
        assert_eq!(
            shared(NEW, Some("fov:1"), "1.21.1").0,
            shared(NEW, None, "1.21.1").0
        );
    }
}
