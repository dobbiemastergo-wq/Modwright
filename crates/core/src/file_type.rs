//! Opening `.mrpack` files, and Packyard's own `.packyard` files, in Packyard when the
//! player double-clicks them.
//!
//! Packyard always offers to, so it is in the "Open with" list. It only becomes the
//! app that opens them if there is none yet, or when the player asks for it.

use std::path::Path;

use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};

use crate::{Error, Result};

const COMMAND: &str = r"shell\open\command";
/// Which app opened them before, to give it back when Packyard is uninstalled.
const BEFORE: &str = "Before";
/// The name of a key's own value.
const DEFAULT: &str = "";

pub struct FileType {
    ending: &'static str,
    /// What Windows knows our way of opening them by.
    ours: &'static str,
    /// What Windows calls such a file.
    title: &'static str,
    /// Where apps say what they open, for this player and for the whole PC.
    classes: String,
    /// What the player chose in Windows itself, which only Windows may change.
    choice: String,
}

impl FileType {
    pub fn modrinth() -> Self {
        Self::new(".mrpack", "Packyard.mrpack", "Modrinth modpack")
    }

    pub fn packyard() -> Self {
        Self::new(".packyard", "Packyard.packyard", "Packyard modpack")
    }

    fn new(ending: &'static str, ours: &'static str, title: &'static str) -> Self {
        Self {
            ending,
            ours,
            title,
            classes: r"Software\Classes".into(),
            choice: format!(
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{ending}"
            ),
        }
    }
}

impl FileType {
    /// Called every time Packyard starts, as the program may have moved.
    pub fn offer(&self, program: &Path) -> Result<()> {
        let program = program.display();
        let command = format!("\"{program}\" \"%1\"");
        let known = self.open(&format!(r"{}\{COMMAND}", self.ours));
        if known.and_then(|key| text(&key, DEFAULT)).as_ref() != Some(&command) {
            let ours = self.create(self.ours)?;
            set(&ours, DEFAULT, self.title)?;
            set(
                &create(&ours, "DefaultIcon")?,
                DEFAULT,
                &format!("\"{program}\",0"),
            )?;
            set(
                &create(&ours, r"shell\open")?,
                "FriendlyAppName",
                "Packyard",
            )?;
            set(&create(&ours, COMMAND)?, DEFAULT, &command)?;
            set(
                &self.create(&format!(r"{}\OpenWithProgids", self.ending))?,
                self.ours,
                "",
            )?;
            tell_windows();
        }
        if self.opener().is_none() && !self.others_offer() {
            self.make_default()?;
        }
        Ok(())
    }

    pub fn is_ours(&self) -> bool {
        self.opener().as_deref() == Some(self.ours)
    }

    /// The player wants Packyard to open them. False if they once chose another app
    /// in Windows, because then they have to change it there.
    pub fn take(&self) -> Result<bool> {
        self.make_default()?;
        Ok(self.is_ours())
    }

    /// Leaves everything the way it was without Packyard.
    pub fn clean_up(&self) -> Result<()> {
        if let Some(ending) = self.open_to_change(self.ending) {
            if text(&ending, DEFAULT).as_deref() == Some(self.ours) {
                let before = self.open(self.ours).and_then(|ours| text(&ours, BEFORE));
                match before.filter(|app| self.works(app)) {
                    Some(app) => set(&ending, DEFAULT, &app)?,
                    None => ending.remove_value(DEFAULT).map_err(failed)?,
                }
            }
            if let Ok(offers) = ending.options().read().write().open("OpenWithProgids") {
                let _ = offers.remove_value(self.ours);
            }
        }
        if self.open(self.ours).is_some() {
            let classes = CURRENT_USER.create(&self.classes).map_err(failed)?;
            classes.remove_tree(self.ours).map_err(failed)?;
            tell_windows();
        }
        Ok(())
    }

    fn make_default(&self) -> Result<()> {
        let ending = self.create(self.ending)?;
        let before = text(&ending, DEFAULT);
        if before.as_deref() == Some(self.ours) {
            return Ok(());
        }
        if let Some(app) = before {
            set(&self.create(self.ours)?, BEFORE, &app)?;
        }
        set(&ending, DEFAULT, self.ours)?;
        tell_windows();
        Ok(())
    }

    /// What opens them now, if that is still installed.
    fn opener(&self) -> Option<String> {
        let chosen = [r"UserChoiceLatest\ProgId", "UserChoice"]
            .into_iter()
            .find_map(|key| {
                let key = CURRENT_USER.open(format!(r"{}\{key}", self.choice)).ok()?;
                text(&key, "ProgId")
            });
        chosen.or_else(|| {
            [CURRENT_USER, LOCAL_MACHINE].into_iter().find_map(|root| {
                let key = root
                    .open(format!(r"{}\{}", self.classes, self.ending))
                    .ok()?;
                text(&key, DEFAULT).filter(|app| self.works(app))
            })
        })
    }

    fn others_offer(&self) -> bool {
        [CURRENT_USER, LOCAL_MACHINE].into_iter().any(|root| {
            let key = root.open(format!(r"{}\{}\OpenWithProgids", self.classes, self.ending));
            key.is_ok_and(|key| {
                let values = key.values().into_iter().flatten();
                values
                    .into_iter()
                    .any(|(app, _)| app != self.ours && self.works(&app))
            })
        })
    }

    /// Uninstalled apps can leave their name behind.
    fn works(&self, app: &str) -> bool {
        let command = format!(r"{}\{app}\{COMMAND}", self.classes);
        CURRENT_USER.open(&command).is_ok() || LOCAL_MACHINE.open(&command).is_ok()
    }

    fn open(&self, path: &str) -> Option<Key> {
        CURRENT_USER.open(format!(r"{}\{path}", self.classes)).ok()
    }

    fn open_to_change(&self, path: &str) -> Option<Key> {
        let path = format!(r"{}\{path}", self.classes);
        CURRENT_USER.options().read().write().open(path).ok()
    }

    fn create(&self, path: &str) -> Result<Key> {
        create(CURRENT_USER, &format!(r"{}\{path}", self.classes))
    }
}

pub(crate) fn create(key: &Key, path: &str) -> Result<Key> {
    key.create(path).map_err(failed)
}

pub(crate) fn text(key: &Key, name: &str) -> Option<String> {
    key.get_string(name).ok().filter(|text| !text.is_empty())
}

pub(crate) fn set(key: &Key, name: &str, value: &str) -> Result<()> {
    key.set_string(name, value).map_err(failed)
}

pub(crate) fn failed(e: impl std::fmt::Display) -> Error {
    Error::msg(format!(
        "Windows didn't let Packyard change what it opens: {e}"
    ))
}

/// So that Explorer shows the right icon without signing in again.
pub(crate) fn tell_windows() {
    use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
    // SAFETY: this kind of message has nothing else with it.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part of the registry that Windows itself doesn't look at.
    struct Scratch(String);

    impl Scratch {
        fn new() -> (Self, FileType) {
            let root = format!(r"Software\Packyard tests\{}", uuid::Uuid::new_v4());
            let file_type = FileType {
                classes: format!(r"{root}\Classes"),
                choice: format!(r"{root}\Choice"),
                ..FileType::modrinth()
            };
            (Self(root), file_type)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = CURRENT_USER.remove_tree(&self.0);
        }
    }

    fn install_other(file_type: &FileType) {
        let command = file_type.create(&format!(r"Other\{COMMAND}")).unwrap();
        set(&command, DEFAULT, "other.exe").unwrap();
    }

    #[test]
    fn opens_them_if_nothing_else_does() {
        let (_scratch, file_type) = Scratch::new();
        // Left behind by an app that is gone.
        set(
            &file_type.create(file_type.ending).unwrap(),
            DEFAULT,
            "Gone",
        )
        .unwrap();
        file_type.offer(Path::new(r"C:\a\packyard.exe")).unwrap();
        assert!(file_type.is_ours());
        file_type.offer(Path::new(r"C:\b\packyard.exe")).unwrap();
        let command = file_type
            .open(&format!(r"{}\{COMMAND}", file_type.ours))
            .unwrap();
        assert_eq!(
            text(&command, DEFAULT).unwrap(),
            r#""C:\b\packyard.exe" "%1""#
        );

        file_type.clean_up().unwrap();
        assert!(!file_type.is_ours() && file_type.open(file_type.ours).is_none());
        assert_eq!(
            text(&file_type.open(file_type.ending).unwrap(), DEFAULT),
            None
        );
        file_type.clean_up().unwrap();
    }

    #[test]
    fn leaves_another_app_alone_until_asked() {
        let (_scratch, file_type) = Scratch::new();
        install_other(&file_type);
        set(
            &file_type.create(file_type.ending).unwrap(),
            DEFAULT,
            "Other",
        )
        .unwrap();
        file_type.offer(Path::new("packyard.exe")).unwrap();
        assert_eq!(file_type.opener().as_deref(), Some("Other"));

        assert!(file_type.take().unwrap());
        assert!(file_type.is_ours());
        file_type.clean_up().unwrap();
        assert_eq!(file_type.opener().as_deref(), Some("Other"));
    }

    #[test]
    fn does_not_decide_between_apps_that_offer() {
        let (_scratch, file_type) = Scratch::new();
        install_other(&file_type);
        let offers = file_type.create(&format!(r"{}\OpenWithProgids", file_type.ending));
        set(&offers.unwrap(), "Other", "").unwrap();
        file_type.offer(Path::new("packyard.exe")).unwrap();
        assert_eq!(file_type.opener(), None);
    }

    #[test]
    fn says_so_when_only_windows_can_change_it() {
        let (_scratch, file_type) = Scratch::new();
        let choice = format!(r"{}\UserChoice", file_type.choice);
        set(&create(CURRENT_USER, &choice).unwrap(), "ProgId", "Other").unwrap();
        file_type.offer(Path::new("packyard.exe")).unwrap();
        assert!(!file_type.is_ours());
        assert!(!file_type.take().unwrap());
    }
}
