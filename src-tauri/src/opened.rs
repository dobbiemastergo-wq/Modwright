//! What the player opened Packyard with: a shortcut to a pack or a world, a pack
//! file, or a link from Modrinth's website.

use std::{
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use modwright_core::{
    Error, Found, Imported, InstallLink, PLAY, PLAY_WORLD, Preview, Result, preview,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, ipc::Channel};

use crate::{App, Step, game_settings, reporter};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Request {
    Play {
        id: String,
        /// The folder of a world in the pack.
        world: Option<String>,
    },
    File {
        path: PathBuf,
    },
    Link {
        link: InstallLink,
    },
}

/// Kept until the window asks for it, as it may still be starting.
#[derive(Default)]
pub struct Opened {
    waiting: Mutex<Vec<Request>>,
    /// The window may read these files, and no others.
    files: Mutex<Vec<PathBuf>>,
}

impl Opened {
    pub fn at_start() -> Self {
        let arguments = std::env::args_os().skip(1);
        let arguments = arguments.map(|a| a.to_string_lossy().into_owned());
        let folder = std::env::current_dir().unwrap_or_default();
        let opened = Self::default();
        opened.add(arguments, &folder);
        opened
    }

    fn add(&self, arguments: impl Iterator<Item = String>, folder: &Path) {
        for argument in arguments {
            let Some(request) = read(&argument, folder) else {
                continue;
            };
            if let Request::File { path } = &request {
                lock(&self.files).push(path.clone());
            }
            lock(&self.waiting).push(request);
        }
    }

    fn file(&self, path: PathBuf) -> Result<PathBuf> {
        if lock(&self.files).contains(&path) {
            Ok(path)
        } else {
            Err(Error::msg("Open this file from its folder again"))
        }
    }
}

/// Packyard was opened again while it was open.
pub fn ask(handle: &AppHandle, arguments: impl Iterator<Item = String>, folder: &Path) {
    handle.state::<Opened>().add(arguments, folder);
    let _ = handle.emit("opened", ());
}

fn read(argument: &str, folder: &Path) -> Option<Request> {
    if let Some(id) = argument.strip_prefix(PLAY) {
        let id = id.to_owned();
        return Some(Request::Play { id, world: None });
    }
    if let Some(place) = argument.strip_prefix(PLAY_WORLD) {
        let (id, world) = place.split_once('/')?;
        return Some(Request::Play {
            id: id.to_owned(),
            world: Some(world.to_owned()),
        });
    }
    if let Some(link) = InstallLink::read(argument) {
        return Some(Request::Link { link });
    }
    let path = folder.join(argument);
    let ending = path.extension()?;
    ["mrpack", "packyard"]
        .iter()
        .any(|known| ending.eq_ignore_ascii_case(known))
        .then_some(Request::File { path })
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[tauri::command]
pub fn take_opened(opened: State<'_, Opened>) -> Vec<Request> {
    std::mem::take(&mut lock(&opened.waiting))
}

/// Nothing if Packyard can't show what the link is about.
#[tauri::command]
pub async fn follow_install_link(app: App<'_>, link: InstallLink) -> Result<Option<Found>> {
    app.api.follow_install_link(&link).await
}

#[tauri::command(async)]
pub fn preview_opened(opened: State<'_, Opened>, path: PathBuf) -> Result<Preview> {
    preview(&opened.file(path)?)
}

#[tauri::command]
pub async fn import_opened(
    app: App<'_>,
    opened: State<'_, Opened>,
    path: PathBuf,
    progress: Channel<Step>,
) -> Result<Imported> {
    let file = opened.file(path)?;
    let store = app.store.lock().await.clone();
    let report = reporter(progress.clone());
    let work = store.import_any(&app.api, &file, &report);
    let imported = app.downloads.run(&progress, work).await?;
    game_settings::start(&*app.store.lock().await, &imported.pack);
    Ok(imported)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_what_it_was_opened_with() {
        let folder = Path::new("folder");
        let id = "6f1c1f0e-0f43-4b4c-9d3b-1f1f6a1f0a11";
        assert_eq!(
            read(&format!("--play-pack={id}"), folder),
            Some(Request::Play {
                id: id.into(),
                world: None
            })
        );
        assert_eq!(
            read(&format!("--play-world={id}/New World"), folder),
            Some(Request::Play {
                id: id.into(),
                world: Some("New World".into())
            })
        );
        assert_eq!(
            read("My pack.MRPACK", folder),
            Some(Request::File {
                path: folder.join("My pack.MRPACK")
            })
        );
        assert!(read("My pack.packyard", folder).is_some());
        assert_eq!(
            read("modrinth://modpack/some-pack", folder),
            Some(Request::Link {
                link: InstallLink::Project("some-pack".into())
            })
        );
        for other in ["", "--flag", "notes.txt", "mrpack"] {
            assert_eq!(read(other, folder), None, "{other}");
        }
    }

    #[test]
    fn only_gives_files_that_were_opened() {
        let opened = Opened::default();
        opened.add(["a.mrpack".to_owned()].into_iter(), Path::new("folder"));
        assert!(opened.file(Path::new("folder").join("a.mrpack")).is_ok());
        assert!(opened.file("b.mrpack".into()).is_err());
    }
}
