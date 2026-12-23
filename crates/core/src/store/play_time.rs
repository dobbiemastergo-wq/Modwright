//! Works out how long a pack has been played from the times in its logs. The
//! official launcher starts the game, so it also counts games that were played
//! while Modwright was closed.

use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader},
    path::Path,
};

use serde::Serialize;

use super::{
    Store,
    logs::open,
    screenshots::{changed, files_in},
};
use crate::Result;

/// What was counted before, so that it still counts after its log is deleted.
const COUNTED: &str = "play-time.json";
const DAY: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlayTime {
    pub seconds: u64,
    /// Seconds since 1970.
    pub last_played: Option<u64>,
}

impl Store {
    pub fn play_time(&self, id: &str) -> Result<PlayTime> {
        let pack = self.folder(id)?;
        let file = pack.join(COUNTED);
        let known = fs::read(&file).ok();
        // Games by when they started, because logs can get another name.
        let known: BTreeMap<String, u64> = known
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default();

        let mut games = known.clone();
        let logs = pack.join("files").join("logs");
        for (name, path) in files_in(&logs)? {
            // `2026-12-23-1.log.gz`
            let Some(day) = name.get(..10).filter(|_| name.ends_with(".log.gz")) else {
                continue;
            };
            if !day.starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            // Finished logs don't change, so the start is enough to know them by.
            let Some(start) = first_time(&path) else {
                continue;
            };
            let key = format!("{day} {start}");
            games.entry(key).or_insert_with(|| length(&path));
        }
        if games != known {
            let temp = pack.join("play-time.json.tmp");
            fs::write(&temp, serde_json::to_vec_pretty(&games)?)?;
            fs::rename(temp, file)?;
        }

        let latest = logs.join("latest.log");
        let played = latest.is_file().then(|| changed(&latest));
        Ok(PlayTime {
            // This one can still get longer, so it isn't kept.
            seconds: games.values().sum::<u64>() + played.map_or(0, |_| length(&latest)),
            last_played: played,
        })
    }
}

fn lines(path: &Path) -> impl Iterator<Item = u64> {
    let reader = open(path).map(BufReader::new).ok();
    let lines = reader.into_iter().flat_map(|r| r.split(b'\n'));
    // A damaged log counts as far as it can be read.
    lines
        .map_while(|line| line.ok())
        .filter_map(|l| time_of(&l))
}

fn first_time(path: &Path) -> Option<u64> {
    lines(path).next()
}

/// Seconds between the first and the last line.
fn length(path: &Path) -> u64 {
    let mut total = 0;
    let mut previous = None;
    for now in lines(path) {
        let before = previous.replace(now).unwrap_or(now);
        if now >= before {
            total += now - before;
        } else if before - now > DAY / 2 {
            total += DAY + now - before;
        } else {
            // Lines can be slightly out of order.
            previous = Some(before);
        }
    }
    total
}

/// Seconds since midnight, from `[12:00:00] …` or `[23Dec2026 12:00:00.123] …`.
fn time_of(line: &[u8]) -> Option<u64> {
    let inside = line.strip_prefix(b"[")?;
    let inside = &inside[..inside.iter().position(|b| *b == b']')?];
    let time = inside.rsplit(|b| *b == b' ').next()?;
    let time = std::str::from_utf8(time.get(..8)?).ok()?;
    let mut parts = time.split(':').map(|part| part.parse::<u64>());
    let (hour, minute, second) = (parts.next()?, parts.next()?, parts.next()?);
    Some(hour.ok()? * 3600 + minute.ok()? * 60 + second.ok()?)
}
