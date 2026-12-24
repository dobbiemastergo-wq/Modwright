//! Finds the packs in the Modrinth App. Nothing of that app is ever changed.

use std::path::{Path, PathBuf};

use reqwest::Url;
use rusqlite::{Connection, OpenFlags, OptionalExtension};

use crate::{App, AppPack, Error, Loader, Result, paths::safe_file_name};

/// The app moved from `profiles` to `instances` in 2026. Players may have either.
const INSTANCES: &str = "
    SELECT i.path, i.name, c.game_version, c.loader, c.loader_version
    FROM instances i JOIN instance_content_sets c ON c.id = i.applied_content_set_id
    ORDER BY COALESCE(i.last_played, 0) DESC, i.name";
const PROFILES: &str = "
    SELECT path, name, game_version, mod_loader, mod_loader_version
    FROM profiles ORDER BY COALESCE(last_played, 0) DESC, name";

pub struct ModrinthApp {
    folder: PathBuf,
}

impl ModrinthApp {
    /// `folder` is where the app keeps its data: `%APPDATA%\ModrinthApp`.
    pub fn at(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
        }
    }

    /// Its packs, last played first. Empty if the app isn't on this PC.
    pub fn packs(&self) -> Result<Vec<AppPack>> {
        self.read()
    }

    fn read(&self) -> Result<Vec<AppPack>> {
        let database = self.folder.join("app.db");
        if !database.is_file() {
            return Ok(Vec::new());
        }
        query(&self.folder, &database).map_err(|e| {
            Error::msg(format!(
                "Couldn't read the Modrinth App's list of packs: {e}"
            ))
        })
    }
}

fn query(folder: &Path, database: &Path) -> rusqlite::Result<Vec<AppPack>> {
    let db = open(database)?;
    let custom: Option<String> = db
        .query_row("SELECT custom_dir FROM settings", [], |row| row.get(0))
        .optional()?
        .flatten();
    let profiles = custom.map_or(folder.to_owned(), PathBuf::from);
    let profiles = profiles.join("profiles");

    let sql = if db.table_exists(None, "instances")? {
        INSTANCES
    } else {
        PROFILES
    };
    let mut statement = db.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        let loader: String = row.get(3)?;
        let folder: String = row.get(0)?;
        Ok(AppPack {
            app: App::Modrinth,
            game: profiles.join(&folder),
            folder,
            name: row.get(1)?,
            minecraft: row.get(2)?,
            loader: Loader::ALL
                .into_iter()
                .chain([Loader::Vanilla])
                .find(|l| l.name().eq_ignore_ascii_case(&loader)),
            loader_version: row.get(4)?,
        })
    })?;
    let mut packs = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    packs.retain(|p| safe_file_name(&p.folder).is_ok() && p.game.is_dir());
    Ok(packs)
}

/// Opens the database without being able to change it. The app may be running, so
/// its latest changes can still be in the `-wal` file. SQLite would create that
/// file when it isn't there, unless it is told that nobody is writing.
fn open(database: &Path) -> rusqlite::Result<Connection> {
    let mut wal = database.as_os_str().to_owned();
    wal.push("-wal");
    let mode = if Path::new(&wal).exists() {
        "mode=ro"
    } else {
        "immutable=1"
    };
    let mut address = Url::from_file_path(database)
        .map_err(|()| rusqlite::Error::InvalidPath(database.to_owned()))?;
    address.set_query(Some(mode));
    Connection::open_with_flags(
        address.as_str(),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
}
