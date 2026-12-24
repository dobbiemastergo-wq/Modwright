//! Shortcuts on the desktop that open Packyard and play a pack or a world in it.

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{Error, Result, paths::file_name_for};

/// What a shortcut starts Packyard with, followed by the pack's id. It is also how
/// a shortcut is recognised later, so it stays the same, and no other app uses it.
pub const PLAY: &str = "--play-pack=";
/// The same for a world, followed by the pack's id, a slash and the world's folder.
pub const PLAY_WORLD: &str = "--play-world=";
/// Real ones are a few kilobytes.
const MAX_BYTES: u64 = 1024 * 1024;

/// What a shortcut plays.
#[derive(Debug, Clone, Copy)]
pub struct Shortcut<'a> {
    pub pack_id: &'a str,
    /// The folder of a world.
    pub world: Option<&'a str>,
}

impl Shortcut<'_> {
    fn arguments(self) -> String {
        match self.world {
            None => format!("{PLAY}{}", self.pack_id),
            // The quotes keep a name with spaces together. The last one also tells
            // it apart from a longer name, and no folder has one in its name.
            Some(world) => format!("\"{PLAY_WORLD}{}/{world}\"", self.pack_id),
        }
    }
}

/// The player's desktop, wherever Windows or OneDrive keeps it.
pub struct Desktop(PathBuf);

impl Desktop {
    #[cfg(windows)]
    pub fn find() -> Result<Self> {
        use windows::Win32::{
            System::Com::CoTaskMemFree,
            UI::Shell::{FOLDERID_Desktop, KF_FLAG_DEFAULT, SHGetKnownFolderPath},
        };
        // SAFETY: Windows gives a text that ends in a zero, which is copied before
        // it is freed.
        let path = unsafe {
            let text = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None);
            let text = text.map_err(|e| Error::msg(format!("Couldn't find your desktop: {e}")))?;
            let path = text.to_hstring().to_os_string();
            CoTaskMemFree(Some(text.0.cast()));
            path
        };
        Ok(Self(path.into()))
    }

    #[cfg(not(windows))]
    pub fn find() -> Result<Self> {
        Err(Error::msg("Desktop shortcuts only work on Windows for now"))
    }

    /// Does nothing if there is one already, whatever it is called now.
    pub fn add(&self, program: &Path, shortcut: Shortcut, name: &str) -> Result<()> {
        if self.has(shortcut) {
            return Ok(());
        }
        let name = file_name_for(name);
        let mut link = self.0.join(format!("{name}.lnk"));
        let mut number = 2;
        while link.exists() {
            link = self.0.join(format!("{name} ({number}).lnk"));
            number += 1;
        }
        write(&link, program, &shortcut.arguments())
    }

    pub fn has(&self, shortcut: Shortcut) -> bool {
        !self.with(&shortcut.arguments()).is_empty()
    }

    pub fn remove(&self, shortcut: Shortcut) -> Result<()> {
        self.remove_with(&shortcut.arguments())
    }

    /// The pack's own shortcut and those of its worlds.
    pub fn remove_pack(&self, pack_id: &str) -> Result<()> {
        self.remove_with(&format!("{PLAY}{pack_id}"))?;
        self.remove_with(&format!("{PLAY_WORLD}{pack_id}/"))
    }

    pub fn remove_all(&self) -> Result<()> {
        self.remove_with(PLAY)?;
        self.remove_with(PLAY_WORLD)
    }

    fn remove_with(&self, text: &str) -> Result<()> {
        for link in self.with(text) {
            fs::remove_file(link)?;
        }
        Ok(())
    }

    /// Shortcuts keep what they start a program with as UTF-16.
    fn with(&self, text: &str) -> Vec<PathBuf> {
        let text: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let entries = fs::read_dir(&self.0).into_iter().flatten().flatten();
        entries
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
                    && fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES)
                    && fs::read(path).is_ok_and(|b| b.windows(text.len()).any(|w| w == text))
            })
            .collect()
    }
}

#[cfg(windows)]
fn write(link: &Path, program: &Path, arguments: &str) -> Result<()> {
    use windows::{
        Win32::{
            System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize, IPersistFile,
            },
            UI::Shell::{IShellLinkW, ShellLink},
        },
        core::{HSTRING, Interface},
    };

    let save = || -> windows::core::Result<()> {
        // SAFETY: these get valid texts, and are only used while COM is on.
        unsafe {
            let shortcut: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            shortcut.SetPath(&HSTRING::from(program))?;
            shortcut.SetArguments(&HSTRING::from(arguments))?;
            let file: IPersistFile = shortcut.cast()?;
            file.Save(&HSTRING::from(link), true)
        }
    };
    // On a thread of its own, because COM is turned on for a whole thread.
    let saved = std::thread::scope(|scope| {
        let work = scope.spawn(|| {
            // SAFETY: turned off again on the same thread, after everything is dropped.
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
            let saved = save();
            unsafe { CoUninitialize() };
            saved
        });
        work.join()
    });
    match saved {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(Error::msg(format!("Couldn't make the shortcut: {e}"))),
        Err(_) => Err(Error::msg("Couldn't make the shortcut")),
    }
}

/// Something with the same text in it, so that the rest can be tested.
#[cfg(not(windows))]
fn write(link: &Path, program: &Path, arguments: &str) -> Result<()> {
    let text = format!("{} {arguments}", program.display());
    let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    Ok(fs::write(link, bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(pack_id: &str) -> Shortcut<'_> {
        Shortcut {
            pack_id,
            world: None,
        }
    }

    #[test]
    fn makes_one_shortcut_for_each_pack_and_finds_it_again() {
        let folder = tempfile::tempdir().unwrap();
        let names = || {
            let mut names: Vec<_> = fs::read_dir(folder.path())
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };
        let desktop = Desktop(folder.path().to_owned());
        let program = std::env::current_exe().unwrap();
        let theirs = folder.path().join("Other game.lnk");
        fs::write(&theirs, "someone else's").unwrap();

        desktop.add(&program, pack("a"), "Zoë: 🎮?").unwrap();
        desktop.add(&program, pack("a"), "Another name").unwrap();
        desktop.add(&program, pack("b"), "Zoë: 🎮?").unwrap();
        assert_eq!(
            names(),
            ["Other game.lnk", "Zoë- 🎮- (2).lnk", "Zoë- 🎮-.lnk"]
        );
        // The player may call it something else.
        fs::rename(
            folder.path().join("Zoë- 🎮-.lnk"),
            folder.path().join("Mine.lnk"),
        )
        .unwrap();
        assert!(desktop.has(pack("a")) && desktop.has(pack("b")) && !desktop.has(pack("c")));

        desktop.remove(pack("a")).unwrap();
        assert!(!desktop.has(pack("a")) && desktop.has(pack("b")));
        desktop.remove_all().unwrap();
        assert_eq!(names(), ["Other game.lnk"]);

        let world = |folder| Shortcut {
            pack_id: "a",
            world: Some(folder),
        };
        desktop.add(&program, world("Home 2"), "Home 2").unwrap();
        assert!(desktop.has(world("Home 2")) && !desktop.has(world("Home")));
        assert!(!desktop.has(pack("a")));
        desktop.add(&program, world("Home"), "Home").unwrap();
        desktop.remove(world("Home")).unwrap();
        assert_eq!(names(), ["Home 2.lnk", "Other game.lnk"]);
        desktop.remove_pack("a").unwrap();
        assert_eq!(names(), ["Other game.lnk"]);
    }
}
