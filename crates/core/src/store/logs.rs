//! Logs and crash reports, readable and without anything private.

use std::{fs::File, io::Read, path::Path};

use flate2::read::MultiGzDecoder;
use serde::Serialize;

use super::{
    Store,
    last_run::{java_crash_details, suspects, tail},
    read_pack,
    screenshots::{changed, files_in},
};
use crate::{
    Error, Result,
    crash::{Ending, clues, core_of, ending, summary},
    privacy::clean,
};

/// More than this is never read, so a broken mod's endless log can't fill the memory.
const MAX_BYTES: u64 = 64 * 1024 * 1024;
/// What is shown. The end of a log is what matters.
const SHOWN_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LogKind {
    Log,
    Crash,
    /// Java itself crashed, and wrote about it.
    Java,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LogFile {
    pub name: String,
    pub kind: LogKind,
    /// Seconds since 1970. For older logs this is when the next game started.
    pub changed: u64,
}

#[derive(Debug, Serialize)]
pub struct LogText {
    pub text: String,
    /// The start was left out because it is so long.
    pub cut: bool,
    pub crashed: bool,
    /// Titles of the mods a crash points at, the most likely first.
    pub suspects: Vec<String>,
    /// One or a few lines that say what went wrong.
    pub details: String,
}

impl Store {
    /// Crash reports and logs, each with the newest first.
    pub fn logs(&self, id: &str) -> Result<Vec<LogFile>> {
        let game = self.game_folder(id)?;
        let mut all = Vec::new();
        for (folder, start, end, kind) in [
            ("crash-reports", "crash-", ".txt", LogKind::Crash),
            (".", "hs_err_pid", ".log", LogKind::Java),
            ("logs", "", ".log.gz", LogKind::Log),
            ("logs", "latest", ".log", LogKind::Log),
        ] {
            for (name, path) in files_in(&game.join(folder))? {
                // Debug logs say the same as the others, with a lot of noise.
                let fits = name.starts_with(start) && name.ends_with(end);
                if fits && !name.starts_with("debug") {
                    let changed = changed(&path);
                    all.push(LogFile {
                        name,
                        kind,
                        changed,
                    });
                }
            }
        }
        all.sort_by_key(|log| {
            let old = log.name.ends_with(".gz");
            let number = if old { number(&log.name) } else { Vec::new() };
            (
                log.kind == LogKind::Log,
                old,
                std::cmp::Reverse((number, log.changed)),
            )
        });
        Ok(all)
    }

    pub fn read_log(&self, id: &str, name: &str) -> Result<LogText> {
        let missing = || Error::msg("That log no longer exists");
        let all = self.logs(id)?;
        let log = all.iter().find(|l| l.name == name).ok_or_else(missing)?;
        let game = self.game_folder(id)?;
        let folder = match log.kind {
            LogKind::Log => game.join("logs"),
            LogKind::Crash => game.join("crash-reports"),
            LogKind::Java => game.clone(),
        };
        let text = read(&folder.join(name))?;

        let core = match log.kind {
            LogKind::Java => String::new(),
            LogKind::Crash => core_of(&text).to_owned(),
            LogKind::Log => tail(&text),
        };
        let crashed = log.kind != LogKind::Log || ending(&text) == Ending::Crashed;
        let mut found = Vec::new();
        let mut details = String::new();
        if log.kind == LogKind::Java {
            details = java_crash_details();
        } else if crashed {
            let pack = read_pack(&self.folder(id)?)?;
            let mods = suspects(&pack, &game, &clues(&core), &[])?;
            found = mods.into_iter().map(|s| s.title).collect();
            details = clean(&summary(&core));
        }

        let end = end_of(&text);
        Ok(LogText {
            cut: end.len() < text.len(),
            text: clean(end),
            crashed,
            suspects: found,
            details,
        })
    }
}

/// `2026-12-23-10.log.gz` comes after `2026-12-23-9.log.gz`.
fn number(name: &str) -> Vec<u32> {
    let parts = name.split(|c: char| !c.is_ascii_digit());
    parts.filter_map(|part| part.parse().ok()).collect()
}

fn end_of(text: &str) -> &str {
    let start = text.len().saturating_sub(SHOWN_BYTES);
    if start == 0 {
        return text;
    }
    let line = text.as_bytes()[start..].iter().position(|b| *b == b'\n');
    // Right after a line break is never in the middle of a character.
    line.map_or(text, |at| &text[start + at + 1..])
}

/// Opens a log, unpacking it if needed.
pub(super) fn open(path: &Path) -> Result<Box<dyn Read>> {
    let file = File::open(path)?;
    Ok(if path.extension().is_some_and(|e| e == "gz") {
        Box::new(MultiGzDecoder::new(file))
    } else {
        Box::new(file)
    })
}

fn read(path: &Path) -> Result<String> {
    let mut data = Vec::new();
    let result = open(path)?.take(MAX_BYTES).read_to_end(&mut data);
    // A power cut can leave half a log, and that half can still be read.
    if data.is_empty() {
        result?;
    }
    Ok(String::from_utf8_lossy(&data).into_owned())
}
