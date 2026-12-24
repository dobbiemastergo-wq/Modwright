//! Files with one setting on each line: `.properties`, and the `.cfg` files that
//! Forge used to have.

use super::{ConfigValue, Contents, bare, setting};

/// Each line with where it starts.
fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut at = 0;
    text.split_inclusive('\n').map(move |line| {
        let start = at;
        at += line.len();
        (start, line)
    })
}

/// The value of a line, and where it is in the whole text.
fn value_of(start: usize, line: &str, from: usize) -> (&str, std::ops::Range<usize>) {
    let value = line[from..].trim();
    let at = start + from + (line[from..].len() - line[from..].trim_start().len());
    // An empty value goes right behind the sign.
    let at = if value.is_empty() { start + from } else { at };
    (value, at..at + value.len())
}

pub fn properties(text: &str) -> Contents {
    let mut found = Contents::default();
    let mut comment = Vec::new();
    let mut continues = false;
    for (start, line) in lines(text) {
        let was = continues;
        continues = ends_open(line);
        let inside = line.trim_start_matches('\u{feff}').trim();
        if was || continues {
            found.more = true;
            comment.clear();
        } else if let Some(note) = inside.strip_prefix(['#', '!']) {
            comment.push(note.trim().to_owned());
        } else if let Some(sign) = sign_in(line) {
            let (raw, at) = value_of(start, line, sign + 1);
            let name = unescape(line[..sign].trim_start_matches('\u{feff}').trim());
            let value = match bare(raw) {
                Some(value @ ConfigValue::Switch(_)) => value,
                // These files don't say if something else than a number is fine too.
                _ => ConfigValue::Text(unescape(raw)),
            };
            found
                .settings
                .push(setting(vec![name], value, &comment, at));
            comment.clear();
        } else {
            comment.clear();
        }
    }
    found
}

/// Whether the value goes on in the next line.
fn ends_open(line: &str) -> bool {
    let line = line.trim_end_matches(['\n', '\r']);
    let slashes = line.len() - line.trim_end_matches('\\').len();
    slashes % 2 == 1 && !line.trim_start().starts_with(['#', '!'])
}

fn sign_in(line: &str) -> Option<usize> {
    let mut escaped = false;
    line.char_indices().find_map(|(i, c)| {
        let found = !escaped && (c == '=' || c == ':');
        escaped = c == '\\' && !escaped;
        found.then_some(i)
    })
}

fn unescape(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                let code = u32::from_str_radix(&hex, 16).ok();
                out.push(code.and_then(char::from_u32).unwrap_or('\u{fffd}'));
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

pub fn escape(value: &str) -> String {
    let mut out = String::new();
    for c in value.trim().chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // Java reads these files as if they have no other letters.
            c if !c.is_ascii() => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
            c => out.push(c),
        }
    }
    out
}

pub fn cfg(text: &str) -> Contents {
    let mut found = Contents::default();
    let mut section: Vec<String> = Vec::new();
    let mut comment: Vec<String> = Vec::new();
    let mut in_list = false;
    for (start, line) in lines(text) {
        let inside = line.trim_start_matches('\u{feff}').trim();
        if in_list {
            in_list = inside != ">";
        } else if let Some(note) = inside.strip_prefix('#') {
            // Lines of only these are there to look nice.
            if !note.is_empty() && note.trim_matches('#').is_empty() {
                continue;
            }
            comment.push(note.trim_matches('#').trim().to_owned());
        } else if let Some(name) = inside.strip_suffix('{') {
            section.push(name.trim().trim_matches('"').to_owned());
            comment.clear();
        } else if inside == "}" {
            section.pop();
            comment.clear();
        } else if inside.ends_with('<') && !inside.contains('=') {
            in_list = true;
            found.more = true;
            comment.clear();
        } else if let Some(sign) = line.find('=') {
            let key = line[..sign].trim_start_matches('\u{feff}').trim();
            let typed = key.split_once(':').filter(|(kind, _)| kind.len() == 1);
            let (kind, key) = typed.map_or((None, key), |(kind, key)| (Some(kind), key));
            let (raw, at) = value_of(start, line, sign + 1);
            let value = match (kind, bare(raw)) {
                (Some("S"), _) | (_, None) => ConfigValue::Text(raw.to_owned()),
                (Some(_), Some(value)) => value,
                (None, Some(value @ ConfigValue::Switch(_))) => value,
                (None, Some(_)) => ConfigValue::Text(raw.to_owned()),
            };
            let own = key.trim().trim_matches('"').to_owned();
            let name = section.iter().cloned().chain([own]).collect();
            found.settings.push(setting(name, value, &comment, at));
            comment.clear();
        } else {
            comment.clear();
        }
    }
    found
}
