//! Opening the links of the install buttons on Modrinth's website, which start with
//! `modrinth://`.
//!
//! Only one app at a time can have such links. Packyard takes them if no other app
//! has them, or when the player asks for it.

use std::path::Path;

use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};

use crate::{
    LINKS, Result,
    file_type::{create, failed, set, tell_windows, text},
};

const COMMAND: &str = r"shell\open\command";
const ICON: &str = "DefaultIcon";
/// The name of a key's own value.
const DEFAULT: &str = "";
/// What Packyard wrote as the command. If the command is another one now, another
/// app took over.
const OURS: &str = "Packyard";
/// The command from before, to give it back when Packyard is uninstalled.
const BEFORE: &str = "Before Packyard";

pub struct LinkType {
    /// Where apps say what they open, for this player and for the whole PC.
    key: String,
    /// What the player chose in Windows itself, which only Windows may change.
    choice: String,
}

impl Default for LinkType {
    fn default() -> Self {
        Self {
            key: format!(r"Software\Classes\{LINKS}"),
            choice: format!(
                r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{LINKS}\UserChoice"
            ),
        }
    }
}

impl LinkType {
    /// Called every time Packyard starts, as the program may have moved.
    pub fn offer(&self, program: &Path) -> Result<()> {
        let is_free = || !self.command().is_some_and(|command| works(&command));
        if self.has_ours() || is_free() {
            self.write(program)?;
        }
        Ok(())
    }

    pub fn is_ours(&self) -> bool {
        let chosen = CURRENT_USER.open(&self.choice).ok();
        let chosen = chosen.and_then(|key| text(&key, "ProgId"));
        self.has_ours() && chosen.is_none_or(|app| app.eq_ignore_ascii_case(LINKS))
    }

    /// The player wants Packyard to open them. False if they once chose another app
    /// in Windows, because then they have to change it there.
    pub fn take(&self, program: &Path) -> Result<bool> {
        self.write(program)?;
        Ok(self.is_ours())
    }

    /// Leaves everything the way it was without Packyard.
    pub fn clean_up(&self) -> Result<()> {
        if !self.has_ours() {
            return Ok(());
        }
        let key = create(CURRENT_USER, &self.key)?;
        match text(&key, BEFORE).filter(|command| works(command)) {
            Some(before) => {
                set(&create(&key, COMMAND)?, DEFAULT, &before)?;
                // Ours is gone soon, and Windows then shows that app's own.
                let _ = key.remove_tree(ICON);
                key.remove_value(OURS).map_err(failed)?;
                key.remove_value(BEFORE).map_err(failed)?;
            }
            None => CURRENT_USER.remove_tree(&self.key).map_err(failed)?,
        }
        tell_windows();
        Ok(())
    }

    fn write(&self, program: &Path) -> Result<()> {
        let program = program.display();
        let command = format!("\"{program}\" \"%1\"");
        let now = self.command();
        let had_ours = self.has_ours();
        if had_ours && now.as_ref() == Some(&command) {
            return Ok(());
        }
        let key = create(CURRENT_USER, &self.key)?;
        if !had_ours && let Some(before) = now {
            set(&key, BEFORE, &before)?;
        }
        set(&key, DEFAULT, "URL:Modrinth")?;
        // Tells Windows that this isn't the ending of a file.
        set(&key, "URL Protocol", "")?;
        set(&create(&key, ICON)?, DEFAULT, &format!("\"{program}\",0"))?;
        set(&create(&key, COMMAND)?, DEFAULT, &command)?;
        set(&key, OURS, &command)?;
        tell_windows();
        Ok(())
    }

    fn has_ours(&self) -> bool {
        let ours = CURRENT_USER.open(&self.key).ok();
        let ours = ours.and_then(|key| text(&key, OURS));
        ours.is_some() && ours == self.command()
    }

    /// What Windows runs now. The player's own apps go before those of the whole PC.
    fn command(&self) -> Option<String> {
        let of = |root: &Key| {
            text(
                &root.open(format!(r"{}\{COMMAND}", self.key)).ok()?,
                DEFAULT,
            )
        };
        of(CURRENT_USER).or_else(|| of(LOCAL_MACHINE))
    }
}

/// Uninstalled apps can leave their command behind.
fn works(command: &str) -> bool {
    let program = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next(),
        None => command.split(" \"").next(),
    };
    program.is_some_and(|program| Path::new(program.trim()).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part of the registry that Windows itself doesn't look at.
    struct Scratch(String);

    impl Scratch {
        fn new() -> (Self, LinkType) {
            let root = format!(r"Software\Packyard tests\{}", uuid::Uuid::new_v4());
            let link_type = LinkType {
                key: format!(r"{root}\{LINKS}"),
                choice: format!(r"{root}\Choice"),
            };
            (Self(root), link_type)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = CURRENT_USER.remove_tree(&self.0);
        }
    }

    /// Another app that opens them, with a program that exists or not.
    fn install_other(link_type: &LinkType, exists: bool) -> String {
        let program = if exists {
            std::env::current_exe().unwrap()
        } else {
            r"C:\gone\other.exe".into()
        };
        let command = format!("\"{}\" \"%1\"", program.display());
        let key = create(CURRENT_USER, &format!(r"{}\{COMMAND}", link_type.key));
        set(&key.unwrap(), DEFAULT, &command).unwrap();
        command
    }

    #[test]
    fn opens_them_if_nothing_else_does() {
        let (_scratch, link_type) = Scratch::new();
        install_other(&link_type, false);
        link_type.offer(Path::new(r"C:\a\packyard.exe")).unwrap();
        assert!(link_type.is_ours());
        link_type.offer(Path::new(r"C:\b\packyard.exe")).unwrap();
        assert!(link_type.is_ours());
        assert_eq!(link_type.command().unwrap(), r#""C:\b\packyard.exe" "%1""#);
        link_type.clean_up().unwrap();
        assert_eq!(link_type.command(), None);
        assert!(CURRENT_USER.open(&link_type.key).is_err());
        link_type.clean_up().unwrap();
    }

    #[test]
    fn leaves_another_app_alone_until_asked() {
        let (_scratch, link_type) = Scratch::new();
        let other = install_other(&link_type, true);
        link_type.offer(Path::new("packyard.exe")).unwrap();
        assert!(!link_type.is_ours());
        assert_eq!(link_type.command().as_ref(), Some(&other));

        assert!(link_type.take(Path::new("packyard.exe")).unwrap());
        link_type.clean_up().unwrap();
        assert_eq!(link_type.command(), Some(other));
        assert!(!link_type.is_ours());
    }

    #[test]
    fn notices_when_another_app_takes_over() {
        let (_scratch, link_type) = Scratch::new();
        link_type.offer(Path::new("packyard.exe")).unwrap();
        let other = install_other(&link_type, true);
        assert!(!link_type.is_ours());
        link_type.clean_up().unwrap();
        assert_eq!(link_type.command(), Some(other));
    }

    #[test]
    fn says_so_when_only_windows_can_change_it() {
        let (_scratch, link_type) = Scratch::new();
        let choice = create(CURRENT_USER, &link_type.choice).unwrap();
        set(&choice, "ProgId", "Other").unwrap();
        assert!(!link_type.take(Path::new("packyard.exe")).unwrap());
    }
}
