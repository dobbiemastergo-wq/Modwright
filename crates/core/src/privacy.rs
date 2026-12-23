//! Takes private things out of a log, so that it can be shared to get help.

use std::{env, sync::LazyLock};

use regex::{NoExpand, Regex, RegexBuilder};

/// What is private in any log, and what to put there instead.
static PATTERNS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    [
        // `C:\Users\name\`, also with doubled or forward slashes.
        (r#"(?i)([\\/]+(?:users|home)[\\/]+)[^\\/\r\n"'<>|:*?]+([\\/])"#, "${1}(user)${2}"),
        (r#"(?i)([\\/]+(?:users|home)[\\/]+)[^\\/\s"'<>|:*?,;()\]]+"#, "${1}(user)"),
        // Sign-in tokens, which start like this whatever they are for.
        (r"\beyJ[\w-]{5,}(?:\.[\w-]*)*", "(token)"),
        (r"(?i)\b(token:)[\w.+/=-]+(?::[\w-]+)?", "${1}(token)"),
        (r"(?i)\b(bearer\s+)[\w.~+/=-]+", "${1}(token)"),
        (
            r#"(?i)((?:access|refresh|client|session|auth|id)[_-]?(?:token|secret)["']?\s*[:=,\s]\s*["']?)[^\s"',;&\])}]+"#,
            "${1}(token)",
        ),
        (r"(?i)(--(?:uuid|xuid|clientId)[,\s=]+)[^\s,\]]+", "${1}(id)"),
        // Servers, which for many players is somebody's home address.
        (r"(?i)(connecting to )[^\s,]+(, ?\d+)?", "${1}(server)"),
        (r"(--(?:server|quickPlayMultiplayer)[,\s=]+)[^\s,\]]+", "${1}(server)"),
        // Not just any four numbers, because versions of mods look like that too.
        (r"((?:^|[\s(])/)\d{1,3}(?:\.\d{1,3}){3}\b", "${1}(address)"),
        (r"\b\d{1,3}(?:\.\d{1,3}){3}(:\d{2,5})\b", "(address)${1}"),
        (r"\b[\w.+-]+@[\w-]+(?:\.[\w-]+)*\.[A-Za-z]{2,}\b", "(email)"),
    ]
    .into_iter()
    .map(|(pattern, with)| (Regex::new(pattern).expect("a valid pattern"), with))
    .collect()
});

/// The names of this PC and of who is using it.
static NAMES: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    let home = env::home_dir().and_then(|home| Some(home.file_name()?.to_str()?.to_owned()));
    let from_windows = ["USERNAME", "COMPUTERNAME"].map(|name| env::var(name).ok());
    let names = from_windows.into_iter().chain([home]).flatten();
    names.filter_map(|name| whole_word(&name)).collect()
});

fn whole_word(name: &str) -> Option<Regex> {
    // Hiding every "player" would make a log unreadable, and gives nothing away.
    const COMMON: [&str; 10] = [
        "user",
        "admin",
        "administrator",
        "player",
        "owner",
        "root",
        "minecraft",
        "game",
        "java",
        "main",
    ];
    let name = name.trim();
    if name.chars().count() < 3 || COMMON.contains(&name.to_lowercase().as_str()) {
        return None;
    }
    let pattern = format!(r"\b{{start-half}}{}\b{{end-half}}", regex::escape(name));
    let regex = RegexBuilder::new(&pattern).case_insensitive(true).build();
    regex.ok()
}

pub fn clean(text: &str) -> String {
    clean_names(text, &NAMES)
}

fn clean_names(text: &str, names: &[Regex]) -> String {
    let mut text = text.to_owned();
    for name in names {
        text = name.replace_all(&text, NoExpand("(user)")).into_owned();
    }
    for (pattern, with) in PATTERNS.iter() {
        text = pattern.replace_all(&text, *with).into_owned();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_what_is_private() {
        let names = [whole_word("Bickr").unwrap()];
        for (from, to) in [
            (
                r"C:\Users\Bickr\Modwright\packs",
                r"C:\Users\(user)\Modwright\packs",
            ),
            (
                r"C:\\Users\\Jan de Boer\\x.jar",
                r"C:\\Users\\(user)\\x.jar",
            ),
            (
                "file:/C:/Users/Jan%20B/x.jar",
                "file:/C:/Users/(user)/x.jar",
            ),
            (r"C:\Users\BICKR~1\AppData", r"C:\Users\(user)\AppData"),
            ("home is /home/jan, ok", "home is /home/(user), ok"),
            ("USERNAME=bickr", "USERNAME=(user)"),
            (
                "Session ID is token:abc.def:1234-56",
                "Session ID is token:(token)",
            ),
            ("got eyJhbGciOi.eyJzdWIi.s-_x!", "got (token)!"),
            (
                "--accessToken abc123 --version 1",
                "--accessToken (token) --version 1",
            ),
            (
                "[--accessToken, abc123, --version]",
                "[--accessToken, (token), --version]",
            ),
            (
                r#"{"access_token": "abc"}"#,
                r#"{"access_token": "(token)"}"#,
            ),
            (
                "Authorization: Bearer abc.def",
                "Authorization: Bearer (token)",
            ),
            ("--uuid 0123abcd --x", "--uuid (id) --x"),
            (
                "Connecting to play.home.nl, 25565",
                "Connecting to (server)",
            ),
            ("lost /82.12.3.4:25565", "lost /(address):25565"),
            ("lost 82.12.3.4:25565", "lost (address):25565"),
            ("mail me@example.com now", "mail (email) now"),
        ] {
            assert_eq!(clean_names(from, &names), to);
        }
    }

    #[test]
    fn leaves_the_rest_alone() {
        let names = [whole_word("Bickr").unwrap()];
        for text in [
            "- jei 19.21.0.247",
            "[12:00:00] [Render thread/INFO]: Setting user: Bickrs",
            "\tat TRANSFORMER/jei@19.21.0.247/mezz.jei.Internal.start(Internal.java:20)",
            "Mod 'Shiny' (shiny) 1.0 requires version 0.100 or later of fabric-api",
            "Loading tokens: 12",
        ] {
            assert_eq!(clean_names(text, &names), text);
        }
        assert!(whole_word("User").is_none());
        assert!(whole_word("Al").is_none());
    }
}
