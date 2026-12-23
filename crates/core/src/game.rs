//! Finds and closes games that were started from a pack, whoever started them.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use uuid::Uuid;

use crate::{Error, Result};

/// Saving a large world can take a while.
const CLOSING_SECONDS: u32 = 30;
/// In half seconds.
const ASK_EVERY: u32 = 6;

/// Ids of the packs whose game is running now.
pub fn playing() -> Vec<String> {
    games().into_iter().map(|(id, _)| id).collect()
}

/// Asks the game to close, like clicking the X on its window, so that it saves
/// the world first. It is never killed.
pub async fn stop(pack_id: &str) -> Result<()> {
    let mine = || {
        let games = games().into_iter();
        games
            .filter_map(|(id, pid)| (id == pack_id).then_some(pid))
            .collect()
    };
    if close(mine, CLOSING_SECONDS).await? {
        return Ok(());
    }
    Err(Error::msg(
        "Minecraft is still open. Close it from the game itself, so your world is saved.",
    ))
}

/// Asks programs to close until none is left, and says whether that worked.
pub(crate) async fn close(find: impl Fn() -> Vec<Pid>, seconds: u32) -> Result<bool> {
    for step in 0..seconds * 2 {
        let open = find();
        if open.is_empty() {
            return Ok(true);
        }
        // Asked again every few seconds, because a game that is still loading
        // may not have a window yet, or may not listen to it.
        if step % ASK_EVERY == 0 {
            for pid in open {
                ask_to_close(pid)?;
            }
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Ok(false)
}

/// Whether any Minecraft is running, also one that isn't from a pack.
pub(crate) fn any_running() -> bool {
    !game_folders().is_empty()
}

fn games() -> Vec<(String, Pid)> {
    let all = game_folders().into_iter();
    all.filter_map(|(folder, pid)| Some((pack_of(&folder)?, pid)))
        .collect()
}

/// The game folder of every Minecraft that is running.
fn game_folders() -> Vec<(PathBuf, Pid)> {
    let Ok(mut system) = System::new() else {
        return Vec::new();
    };
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    system
        .processes()
        .values()
        // On Linux, threads are listed next to the processes they belong to.
        .filter(|p| p.thread_kind().is_none())
        .filter_map(|p| {
            let mut words = p.cmd().iter();
            words.find(|word| *word == "--gameDir")?;
            Some((PathBuf::from(words.next()?), p.pid()))
        })
        .collect()
}

/// The pack a game folder belongs to: `…/packs/<id>/files`.
fn pack_of(game: &Path) -> Option<String> {
    let pack = game.ends_with("files").then(|| game.parent())??;
    let id = pack.file_name()?.to_str()?;
    let in_packs = pack.parent()?.ends_with("packs");
    (in_packs && Uuid::try_parse(id).is_ok()).then(|| id.to_owned())
}

/// Sends every window of the game the message that clicking its X sends.
#[cfg(windows)]
fn ask_to_close(pid: Pid) -> Result<()> {
    use windows_sys::{
        Win32::{
            Foundation::{HWND, LPARAM},
            UI::WindowsAndMessaging::{
                EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
            },
        },
        core::BOOL,
    };

    unsafe extern "system" fn close_if_theirs(window: HWND, pid: LPARAM) -> BOOL {
        let mut owner = 0;
        // SAFETY: Windows passes a valid window, and `owner` outlives the call.
        unsafe {
            GetWindowThreadProcessId(window, &mut owner);
            if owner as LPARAM == pid && IsWindowVisible(window) != 0 {
                PostMessageW(window, WM_CLOSE, 0, 0);
            }
        }
        1 // Go on to the next window.
    }

    // SAFETY: the callback has the right signature and only uses its arguments.
    unsafe { EnumWindows(Some(close_if_theirs), pid.as_u32() as LPARAM) };
    Ok(())
}

#[cfg(not(windows))]
fn ask_to_close(pid: Pid) -> Result<()> {
    std::process::Command::new("kill")
        .arg(pid.to_string())
        .output()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_only_pack_folders() {
        let id = "6f1c1f0e-0f43-4b4c-9d3b-1f1f6a1f0a11";
        let pack = |path: String| pack_of(Path::new(&path));
        assert_eq!(
            pack(format!("/home/me/Modwright/packs/{id}/files")).as_deref(),
            Some(id)
        );
        assert_eq!(pack(format!("/home/me/Modwright/packs/{id}")), None);
        assert_eq!(pack(format!("/elsewhere/{id}/files")), None);
        assert_eq!(pack("/home/me/packs/mine/files".into()), None);
        assert_eq!(pack("files".into()), None);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn sees_a_running_game_and_stops_it() {
        let (id, other) = (Uuid::new_v4().to_string(), Uuid::new_v4().to_string());
        let start = |id: &str| {
            std::process::Command::new("sh")
                .args(["-c", "read wait; true", "sh", "--gameDir"])
                .arg(format!("/tmp/packs/{id}/files"))
                .stdin(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        };
        let (mut game, mut second) = (start(&id), start(&other));
        // Waiting would close its input, which ends it.
        let _input = game.stdin.take();
        // Collects the exit code, or the game would stay in the list as a zombie.
        let waiter = std::thread::spawn(move || game.wait());
        while !(playing().contains(&id) && playing().contains(&other)) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        stop(&id).await.unwrap();
        waiter.join().unwrap().unwrap();
        assert!(!playing().contains(&id));
        assert!(playing().contains(&other), "other packs keep running");
        second.kill().unwrap();
        second.wait().unwrap();
    }
}
