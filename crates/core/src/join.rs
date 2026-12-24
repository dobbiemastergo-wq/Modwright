//! Making the game go straight to a server or a world when it starts.
//!
//! An installation in the official launcher can't hold options for the game, but
//! the version it points to can. Forge passes its own options that way too.

use std::{fmt, net::IpAddr, str::FromStr, time::Duration};

use hickory_resolver::{Resolver, proto::rr::RData};
use serde_json::{Value, json};

use crate::{Error, Result};

pub(crate) const DEFAULT_PORT: u16 = 25565;
const LOOKUP_TIME: Duration = Duration::from_secs(5);

/// Where a server is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Address {
    pub host: String,
    pub port: u16,
}

impl Address {
    /// Whether this is on the player's own network or PC.
    pub(crate) fn is_local(&self) -> bool {
        match self.host.parse() {
            Ok(IpAddr::V4(ip)) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
            Ok(IpAddr::V6(ip)) => {
                ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local()
            }
            Err(_) => self.host == "localhost",
        }
    }
}

/// Lists of servers can come with a pack that someone else made, and this ends
/// up in the game's options, so anything strange is refused.
impl FromStr for Address {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        let odd = || Error::msg(format!("{text:?} isn't the address of a server"));
        let text = text.trim();
        let (host, port) = match text.strip_prefix('[') {
            Some(rest) => {
                let (host, port) = rest.split_once(']').ok_or_else(odd)?;
                (host, port.strip_prefix(':'))
            }
            None => match text.split_once(':') {
                // An IPv6 address without brackets has more of them.
                Some((_, rest)) if rest.contains(':') => (text, None),
                Some((host, port)) => (host, Some(port)),
                None => (text, None),
            },
        };
        let port = port.map_or(Ok(DEFAULT_PORT), str::parse);
        let host = host.trim_end_matches('.').to_lowercase();
        let fits = |c: char| c.is_alphanumeric() || ".-_:".contains(c);
        if host.is_empty() || host.starts_with('-') || !host.chars().all(fits) {
            return Err(odd());
        }
        Ok(Self {
            host,
            port: port.map_err(|_| odd())?,
        })
    }
}

/// Where the game goes when it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    Server(Address),
    /// The name of the world's folder.
    World(String),
}

/// Whether this Minecraft can go straight to a world. Before 1.20 it couldn't.
pub fn opens_worlds(minecraft: &str) -> bool {
    release(minecraft) >= 20
}

/// Whether the game can be told to open a world with this folder. A folder can
/// come with a pack that someone else made. The launcher fills in names such as
/// `${auth_access_token}`, and the game would take a dash for another option.
pub fn can_open(folder: &str) -> bool {
    !folder.starts_with('-') && !folder.contains("${")
}

/// The first Minecraft that e4mc, which opens a world for friends, was made for.
pub fn opens_for_friends(minecraft: &str) -> bool {
    release(minecraft) >= 17
}

/// The first Minecraft with an e4mc that can let only friends in.
pub fn locks_for_friends(minecraft: &str) -> bool {
    release(minecraft) >= 18
}

/// Data packs exist since Minecraft 1.13.
pub fn has_data_packs(minecraft: &str) -> bool {
    release(minecraft) >= 13
}

/// The way the game writes it.
impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match (self.host.contains(':'), self.port) {
            (true, port) => write!(f, "[{}]:{port}", self.host),
            (false, DEFAULT_PORT) => f.write_str(&self.host),
            (false, port) => write!(f, "{}:{port}", self.host),
        }
    }
}

/// The game's options for going somewhere.
pub async fn arguments(minecraft: &str, to: &Destination) -> Vec<String> {
    let address = match to {
        Destination::Server(address) => address,
        Destination::World(folder) => {
            return vec!["--quickPlaySingleplayer".into(), folder.clone()];
        }
    };
    let release = release(minecraft);
    // Minecraft 1.20 replaced the old options.
    if release >= 20 {
        return vec!["--quickPlayMultiplayer".into(), address.to_string()];
    }
    // Before 1.17, the old ones didn't look up where a server really is.
    let found = if release < 17 && address.port == DEFAULT_PORT {
        look_up(&address.host).await
    } else {
        None
    };
    let Address { host, port } = found.unwrap_or_else(|| address.clone());
    vec!["--server".into(), host, "--port".into(), port.to_string()]
}

/// The 21 in 1.21.1. Versions that are named in another way count as new,
/// except for snapshots from before the release they led to.
fn release(minecraft: &str) -> u32 {
    let number = |text: &str| {
        let end = text.find(|c: char| !c.is_ascii_digit());
        text[..end.unwrap_or(text.len())].parse::<u32>().ok()
    };
    if let Some(rest) = minecraft.strip_prefix("1.") {
        return number(rest).unwrap_or(u32::MAX);
    }
    let snapshot = minecraft
        .split_once('w')
        .and_then(|(year, week)| Some(number(year)? * 100 + number(week)?));
    match snapshot {
        Some(..2045) => 16,
        Some(2045..2314) => 19,
        _ => u32::MAX,
    }
}

/// Many servers have a record that says where they really are, such as another
/// port. Without one, the address is right as it is.
pub(crate) async fn look_up(host: &str) -> Option<Address> {
    if host.parse::<IpAddr>().is_ok() {
        return None;
    }
    let resolver = Resolver::builder_tokio().ok()?.build().ok()?;
    let name = format!("_minecraft._tcp.{host}.");
    let lookup = tokio::time::timeout(LOOKUP_TIME, resolver.srv_lookup(name));
    let found = lookup.await.ok()?.ok()?;
    let mut records = found.answers().iter().filter_map(|r| match &r.data {
        RData::SRV(srv) => Some(srv),
        _ => None,
    });
    let record = records.next()?;
    // The answer comes from the internet, so it is checked like any other.
    let host = record.target.to_utf8().parse::<Address>().ok()?.host;
    Some(Address {
        host,
        port: record.port,
    })
}

/// A copy of a version that also has these options.
pub fn version(mut version: Value, id: &str, arguments: &[String]) -> Value {
    version["id"] = json!(format!("{id}-join"));
    // Before Minecraft 1.13 this was one line, which replaces the game's own.
    if let Some(line) = version["minecraftArguments"].as_str() {
        version["minecraftArguments"] = json!(format!("{line} {}", arguments.join(" ")));
        return version;
    }
    let mut all = version["arguments"]["game"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    all.extend(arguments.iter().map(|a| json!(a)));
    version["arguments"]["game"] = json!(all);
    version
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(text: &str) -> Address {
        text.parse().unwrap()
    }

    #[test]
    fn reads_addresses() {
        for (text, host, port) in [
            ("mc.example.net", "mc.example.net", 25565),
            (" MC.Example.net.:25570 ", "mc.example.net", 25570),
            ("10.0.0.2:25565", "10.0.0.2", 25565),
            ("[::1]:7", "::1", 7),
            ("fe80::1", "fe80::1", 25565),
            ("bücher.example", "bücher.example", 25565),
        ] {
            let found = address(text);
            assert_eq!((found.host.as_str(), found.port), (host, port), "{text}");
            assert_eq!(address(&found.to_string()), found);
        }
        for bad in [
            "",
            ":25565",
            "a b",
            "--demo",
            "a:port",
            "a:99999",
            "${auth_access_token}",
            "a\"b",
            "[::1",
        ] {
            assert!(bad.parse::<Address>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn knows_which_addresses_are_local() {
        for local in ["localhost", "127.0.0.1", "192.168.1.5:50000", "[fe80::1]"] {
            assert!(address(local).is_local(), "{local}");
        }
        assert!(!address("mc.example.net").is_local());
        assert!(!address("8.8.8.8").is_local());
    }

    #[test]
    fn knows_how_new_a_version_is() {
        for (minecraft, expected) in [
            ("1.21.1", 21),
            ("1.20-pre1", 20),
            ("1.8.9", 8),
            ("20w14a", 16),
            ("23w13a", 19),
            ("23w14a", u32::MAX),
            ("26.1", u32::MAX),
        ] {
            assert_eq!(release(minecraft), expected, "{minecraft}");
        }
    }

    #[tokio::test]
    async fn uses_the_options_each_version_knows() {
        let server = Destination::Server(address("mc.example.net:7"));
        let new = ["--quickPlayMultiplayer", "mc.example.net:7"];
        assert_eq!(arguments("1.21.1", &server).await, new);
        assert_eq!(arguments("26.1", &server).await, new);
        let old = ["--server", "mc.example.net", "--port", "7"];
        assert_eq!(arguments("1.19.4", &server).await, old);
        assert_eq!(arguments("1.12.2", &server).await, old);

        let world = Destination::World("New World".into());
        let expected = ["--quickPlaySingleplayer", "New World"];
        assert_eq!(arguments("1.21.1", &world).await, expected);
        assert!(opens_worlds("1.20") && opens_worlds("26.1") && !opens_worlds("1.19.4"));
        assert!(can_open("New World (2)") && can_open("$"));
        assert!(!can_open("--demo") && !can_open("${auth_access_token}"));
    }

    #[test]
    fn adds_the_options_to_any_version() {
        let options = ["--server".to_owned(), "a".to_owned()];
        let made = |profile| version(profile, "x", &options);
        assert_eq!(
            made(json!({ "id": "x", "arguments": { "game": ["--fml"], "jvm": ["-D"] } })),
            json!({
                "id": "x-join",
                "arguments": { "game": ["--fml", "--server", "a"], "jvm": ["-D"] },
            })
        );
        let made_new = made(json!({ "id": "x", "inheritsFrom": "1.21.1" }));
        assert_eq!(made_new["arguments"]["game"], json!(options));
        let made_old = made(json!({ "id": "x", "minecraftArguments": "--tweakClass T" }));
        assert_eq!(made_old["minecraftArguments"], "--tweakClass T --server a");
        assert!(made_old.get("arguments").is_none());
    }

    #[tokio::test]
    #[ignore = "uses the internet"]
    async fn live_finds_where_a_server_really_is() {
        // Hypixel has had such a record for years.
        let found = look_up("hypixel.net").await.unwrap();
        assert!(found.host.ends_with("hypixel.net"), "{found}");
        assert_eq!(look_up("example.com").await, None);
    }
}
