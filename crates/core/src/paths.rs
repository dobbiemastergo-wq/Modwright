use std::path::PathBuf;

use crate::{Error, Result};

const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

/// Turns a path from a pack file or website into one that is guaranteed to stay
/// inside the game folder and to be a legal file name on Windows.
pub fn safe_relative(raw: &str) -> Result<PathBuf> {
    let refuse = || Error::msg(format!("Unsafe file path in this pack: {raw:?}"));
    let normal = raw.replace('\\', "/");
    if normal.is_empty() {
        return Err(refuse());
    }
    let mut path = PathBuf::new();
    for part in normal.split('/') {
        let illegal = |c: char| c.is_control() || r#"<>:"|?*"#.contains(c);
        if part.is_empty()
            || part.ends_with(['.', ' '])
            || part.contains(illegal)
            || is_reserved(part)
        {
            return Err(refuse());
        }
        path.push(part);
    }
    Ok(path)
}

/// Same, for something that must be a bare file name.
pub fn safe_file_name(raw: &str) -> Result<&str> {
    if raw.contains(['/', '\\']) {
        return Err(Error::msg(format!("Unsafe file name: {raw:?}")));
    }
    safe_relative(raw)?;
    Ok(raw)
}

/// A file name, without its ending, for something that the player gave a name.
pub fn file_name_for(name: &str) -> String {
    let illegal = |c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c);
    let legal: String = name
        .chars()
        .take(100)
        .map(|c| if illegal(c) { '-' } else { c })
        .collect();
    let legal = legal.trim().trim_end_matches(['.', ' ']);
    if legal.is_empty() || is_reserved(legal) {
        return format!("Pack {legal}").trim_end().to_owned();
    }
    legal.to_owned()
}

/// Windows treats names such as `CON` and `LPT1.txt` as devices, not files.
fn is_reserved(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or_default().trim_end();
    let stem = stem.to_ascii_uppercase();
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix)
            .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
    };
    RESERVED.contains(&stem.as_str()) || numbered("COM") || numbered("LPT")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_file_name_of_any_name() {
        for (name, file) in [
            ("Zoë's pack 🎮", "Zoë's pack 🎮"),
            ("a/b: \"c\"?", "a-b- -c--"),
            (" Hello... ", "Hello"),
            ("..", "Pack"),
            ("con", "Pack con"),
        ] {
            assert_eq!(file_name_for(name), file);
            assert!(safe_file_name(file).is_ok(), "{file}");
        }
    }

    #[test]
    fn accepts_normal_paths() {
        for ok in [
            "mods/a.jar",
            "config/some mod/x.toml",
            "config/.hidden",
            "mods\\b.jar",
        ] {
            assert!(safe_relative(ok).is_ok(), "{ok}");
        }
        assert_eq!(
            safe_relative("mods\\b.jar").unwrap(),
            PathBuf::from("mods/b.jar")
        );
    }

    #[test]
    fn refuses_paths_that_escape_or_are_illegal() {
        for bad in [
            "",
            "/etc/passwd",
            "../x",
            "mods/../../x",
            "mods//x",
            "C:/x",
            "C:\\x",
            "\\\\host\\x",
            "mods/a.jar:stream",
            "mods/nul.txt",
            "mods/com1",
            "mods/x. ",
            "mods/.",
            "a\0b",
        ] {
            assert!(safe_relative(bad).is_err(), "{bad:?}");
        }
        assert!(safe_file_name("a/b.jar").is_err());
    }
}
