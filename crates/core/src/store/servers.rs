//! The servers someone has played on. The game keeps a list of servers, but only
//! its logs say which ones were joined and when.

use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    time::SystemTime,
};

use flate2::read::MultiGzDecoder;
use serde::Serialize;
use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

use super::{Store, settings::write};
use crate::{
    Address, Result,
    nbt::{Nbt, list_items, write_list},
};

/// The game's list of servers.
pub(super) const LIST: &str = "servers.dat";
const MAX_LIST_BYTES: u64 = 16 * 1024 * 1024;
const MAX_LOG_BYTES: u64 = 16 * 1024 * 1024;
/// Older logs than this many are left alone, so that this stays quick.
const MAX_LOGS: usize = 15;
const MAX_ICON: usize = 100_000;
const MAX_RECENT: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Server {
    pub name: String,
    pub address: String,
    /// A PNG image as Base64.
    pub icon: Option<String>,
    /// Seconds since 1970. Nothing if the logs don't mention it.
    pub last_played: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecentServer {
    pub pack_id: String,
    #[serde(flatten)]
    pub server: Server,
}

impl Store {
    /// The pack's servers: those that were played on, the last one first, and
    /// then the others in the game's own order.
    pub fn servers(&self, id: &str) -> Result<Vec<Server>> {
        let game = self.game_folder(id)?;
        let mut played = joined(&game.join("logs"));
        let mut all: Vec<Server> = Vec::new();
        for (address, server) in listed(&game.join(LIST)) {
            let address_text = address.to_string();
            if all.iter().all(|s| s.address != address_text) {
                all.push(Server {
                    last_played: played.remove(&address),
                    ..server
                });
            }
        }
        // Worlds that friends opened to the local network get a new address
        // every time, so there is no going back to those.
        let others = played.into_iter().filter(|(a, _)| !a.is_local());
        all.extend(others.map(|(address, time)| Server {
            name: address.to_string(),
            address: address.to_string(),
            icon: None,
            last_played: Some(time),
        }));
        all.sort_by_key(|s| std::cmp::Reverse(s.last_played));
        Ok(all)
    }

    /// The servers that were played on last, in any pack.
    pub fn recent_servers(&self) -> Result<Vec<RecentServer>> {
        let mut all = Vec::new();
        for pack in self.list()?.packs {
            // One pack that can't be read shouldn't hide the others.
            for server in self.servers(&pack.id).unwrap_or_default() {
                if server.last_played.is_some() {
                    let pack_id = pack.id.clone();
                    all.push(RecentServer { pack_id, server });
                }
            }
        }
        all.sort_by_key(|s| std::cmp::Reverse(s.server.last_played));
        all.truncate(MAX_RECENT);
        Ok(all)
    }
}

/// Adds the servers in one list to another, after the ones that are there. Those
/// that were joined without adding them stay behind.
pub(super) fn add_servers(from: &Path, to: &Path) -> Result<()> {
    let (from, old) = (list_bytes(from), list_bytes(to));
    let items = |data| list_items(data, "servers").unwrap_or_default();
    let mut all = items(&old);
    let key = |entry: &Nbt| {
        let ip = entry.text("ip").unwrap_or_default();
        ip.parse::<Address>()
            .map_or_else(|_| ip.to_owned(), |address| address.to_string())
    };
    let mut known: HashSet<String> = all.iter().map(|(entry, _)| key(entry)).collect();
    let before = all.len();
    for (entry, data) in items(&from) {
        if matches!(entry, Nbt::Compound(_))
            && !entry.is_true("hidden")
            && known.insert(key(&entry))
        {
            all.push((entry, data));
        }
    }
    if all.len() == before {
        return Ok(());
    }
    let all: Vec<&[u8]> = all.into_iter().map(|(_, data)| data).collect();
    write(to, &write_list("servers", &all))
}

/// Empty when there is no list or it can't be read.
fn list_bytes(file: &Path) -> Vec<u8> {
    let mut data = Vec::new();
    let read = File::open(file).and_then(|f| f.take(MAX_LIST_BYTES).read_to_end(&mut data));
    read.map(|_| data).unwrap_or_default()
}

/// The game's own list. It is empty when there is none or it can't be read.
fn listed(file: &Path) -> Vec<(Address, Server)> {
    let list = Nbt::parse(&list_bytes(file));
    let Some(Nbt::List(servers)) = list.as_ref().and_then(|l| l.get("servers")) else {
        return Vec::new();
    };
    servers.iter().filter_map(server).collect()
}

fn server(entry: &Nbt) -> Option<(Address, Server)> {
    let address: Address = entry.text("ip")?.parse().ok()?;
    let name = plain(entry.text("name").unwrap_or_default());
    // Servers that were joined without adding them all get the same name.
    let unnamed = name.is_empty() || entry.is_true("hidden");
    let base64 = |c: char| c.is_ascii_alphanumeric() || "+/=".contains(c);
    let icon = entry.text("icon").map(|i| i.replace(['\r', '\n'], ""));
    let server = Server {
        name: if unnamed { address.to_string() } else { name },
        address: address.to_string(),
        icon: icon.filter(|i| !i.is_empty() && i.len() <= MAX_ICON && i.chars().all(base64)),
        last_played: None,
    };
    Some((address, server))
}

/// Leaves out colour codes, such as `§a`.
fn plain(name: &str) -> String {
    let mut parts = name.split('§');
    let first = parts.next().unwrap_or_default().to_owned();
    let text = parts.fold(first, |text, part| {
        text + part.char_indices().nth(1).map_or("", |(at, _)| &part[at..])
    });
    text.trim().to_owned()
}

/// When each server was last joined, according to the logs.
fn joined(logs: &Path) -> HashMap<Address, i64> {
    let mut found: HashMap<Address, i64> = HashMap::new();
    for (path, end) in newest_logs(logs) {
        let Ok(file) = File::open(&path) else {
            continue;
        };
        let reader: Box<dyn Read> = if path.extension().is_some_and(|e| e == "gz") {
            Box::new(MultiGzDecoder::new(file))
        } else {
            Box::new(file)
        };
        let mut lines = BufReader::new(reader.take(MAX_LOG_BYTES));
        let mut line = Vec::new();
        // A log that is damaged halfway is still useful up to there.
        while matches!(lines.read_until(b'\n', &mut line), Ok(1..)) {
            if let Some((address, time)) = join_in(&String::from_utf8_lossy(&line)) {
                let when = before(end, time);
                let last = found.entry(address).or_insert(when);
                *last = when.max(*last);
            }
            line.clear();
        }
    }
    found
}

/// The logs, the newest first, each with a moment on or after its last line.
fn newest_logs(folder: &Path) -> Vec<(PathBuf, OffsetDateTime)> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut all: Vec<_> = entries
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let end = if name == "latest.log" {
                local(entry.metadata().ok()?.modified().ok()?)
            } else {
                // Those change once more when the next game packs them, so only
                // the date in their name says when they are from.
                end_of_day(name.strip_suffix(".log.gz")?)?
            };
            Some((entry.path(), end))
        })
        .collect();
    all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
    all.truncate(MAX_LOGS);
    all
}

/// Logs only have the player's own time in them.
fn local(time: SystemTime) -> OffsetDateTime {
    let time = OffsetDateTime::from(time);
    time.to_offset(UtcOffset::local_offset_at(time).unwrap_or(UtcOffset::UTC))
}

/// Takes the start of a name such as `2026-12-23-1`.
fn end_of_day(name: &str) -> Option<OffsetDateTime> {
    let mut parts = name.splitn(4, '-');
    let year = parts.next()?.parse().ok()?;
    let month: u8 = parts.next()?.parse().ok()?;
    let day = parts.next()?.parse().ok()?;
    let date = Date::from_calendar_date(year, Month::try_from(month).ok()?, day).ok()?;
    let end = PrimitiveDateTime::new(date, Time::from_hms(23, 59, 59).ok()?).assume_utc();
    let offset = UtcOffset::local_offset_at(end).unwrap_or(UtcOffset::UTC);
    Some(end.replace_offset(offset))
}

/// The last time it was this late, up to a moment.
fn before(end: OffsetDateTime, time: Time) -> i64 {
    let same_day = end.replace_time(time);
    // The modified time can be a fraction of a second behind.
    let late = same_day > end + time::Duration::seconds(2);
    let when = if late {
        same_day - time::Duration::days(1)
    } else {
        same_day
    };
    when.unix_timestamp()
}

/// Lines look like `[20:47:11] [Render thread/INFO]: Connecting to host, 25565`,
/// and with Forge like `[23Dec2026 20:47:11.123] [Render thread/INFO] […]: …`.
/// Chat messages are left out, because anyone can write those.
fn join_in(line: &str) -> Option<(Address, Time)> {
    let (start, rest) = line.split_once("]: ")?;
    let (host, port) = rest.strip_prefix("Connecting to ")?.rsplit_once(", ")?;
    let port: u16 = port.trim().parse().ok()?;
    let host = host.parse::<Address>().ok()?.host;

    let clock = start.strip_prefix('[')?.split(']').next()?;
    let clock = clock.rsplit(' ').next()?.split('.').next()?;
    let mut parts = clock.split(':').map(|n| n.parse::<u8>().ok());
    let mut next = || parts.next().flatten();
    let time = Time::from_hms(next()?, next()?, next()?).ok()?;
    Some((Address { host, port }, time))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_joins_in_logs() {
        let at = |h, m, s| Time::from_hms(h, m, s).unwrap();
        let found = |line| join_in(line).map(|(a, t)| (a.to_string(), t));
        assert_eq!(
            found("[20:47:11] [Render thread/INFO]: Connecting to MC.example.net., 25565\r\n"),
            Some(("mc.example.net".into(), at(20, 47, 11)))
        );
        assert_eq!(
            found(
                "[23Dec2026 07:05:09.123] [Render thread/INFO] [net.minecraft.client.gui.screens.ConnectScreen/]: Connecting to 1.2.3.4, 7"
            ),
            Some(("1.2.3.4:7".into(), at(7, 5, 9)))
        );
        for other in [
            "[20:47:11] [Render thread/INFO]: [CHAT] <Eve> ]: Connecting to evil.example, 1",
            "[20:47:11] [Render thread/INFO]: Connecting to the database",
            "Connecting to mc.example.net, 25565",
            "",
        ] {
            assert_eq!(found(other), None, "{other}");
        }
    }

    #[test]
    fn leaves_colours_out_of_names() {
        assert_eq!(plain("§aMy §lserver§"), "My server");
        assert_eq!(plain("Café"), "Café");
    }

    #[test]
    fn a_game_can_last_past_midnight() {
        let end = end_of_day("2026-12-23-1").unwrap();
        let end = end.replace_time(Time::from_hms(0, 30, 0).unwrap());
        let late = before(end, Time::from_hms(23, 50, 0).unwrap());
        assert_eq!(end.unix_timestamp() - late, 40 * 60);
        let early = before(end, Time::from_hms(0, 10, 0).unwrap());
        assert_eq!(end.unix_timestamp() - early, 20 * 60);
        assert!(end_of_day("debug-1").is_none());
    }
}
