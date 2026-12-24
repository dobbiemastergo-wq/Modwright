//! TOML, which NeoForge, Forge and many other mods use. Only for text that the
//! `toml` library can read, because this doesn't look for mistakes.

use std::collections::HashMap;

use super::{ConfigValue, Contents, Wrong, bare, quoted, setting};

pub fn read(text: &str) -> Result<Contents, Wrong> {
    let mut found = Contents::default();
    let mut section: Vec<String> = Vec::new();
    let mut counts: HashMap<Vec<String>, usize> = HashMap::new();
    let mut comment: Vec<String> = Vec::new();
    let mut at = if text.starts_with('\u{feff}') { 3 } else { 0 };
    while at < text.len() {
        let rest = &text[at..];
        let line = &rest[..rest.find('\n').map_or(rest.len(), |i| i + 1)];
        let start = at + line.len() - line.trim_start().len();
        let inside = line.trim();
        if let Some(note) = inside.strip_prefix('#') {
            comment.push(note.trim().to_owned());
        } else if inside.is_empty() {
            comment.clear();
        } else if inside.starts_with('[') {
            comment.clear();
            let list = inside.starts_with("[[");
            let (name, _) = key(text, start + if list { 2 } else { 1 }, ']')?;
            section = name;
            // Inside a list of sections, this one belongs to the newest.
            for end in 1..section.len() {
                if let Some(count) = counts.get(&section[..end]) {
                    section.insert(end, count.to_string());
                    break;
                }
            }
            if list {
                let count = counts.entry(section.clone()).or_default();
                *count += 1;
                section.push(count.to_string());
            }
        } else {
            let (own, end) = key(text, start, '=')?;
            let from = end + 1 + spaces(&text[end + 1..]);
            let (value, end) = value(text, from)?;
            let rest = &text[end..];
            let behind = rest[..rest.find('\n').unwrap_or(rest.len())].trim();
            if let Some(note) = behind.strip_prefix('#') {
                comment.push(note.trim().to_owned());
            }
            match value {
                Some(value) => {
                    let name = section.iter().cloned().chain(own).collect();
                    let made = setting(name, value, &comment, from..end);
                    found.settings.push(made);
                }
                None => found.more = true,
            }
            comment.clear();
            at = end + rest.find('\n').map_or(rest.len(), |i| i + 1);
            continue;
        }
        at += line.len();
    }
    Ok(found)
}

fn spaces(text: &str) -> usize {
    text.len() - text.trim_start_matches([' ', '\t']).len()
}

/// A name with dots, up to where `until` is.
fn key(text: &str, mut at: usize, until: char) -> Result<(Vec<String>, usize), Wrong> {
    let mut parts = Vec::new();
    loop {
        at += spaces(&text[at..]);
        let c = text[at..].chars().next().ok_or(at)?;
        if c == '"' || c == '\'' {
            let (part, end) = string(text, at)?;
            parts.push(part);
            at = end;
        } else {
            let end = text[at..].find(|c: char| c == '.' || c == until || c.is_whitespace());
            let end = at + end.ok_or(at)?;
            parts.push(text[at..end].to_owned());
            at = end;
        }
        at += spaces(&text[at..]);
        match text[at..].chars().next() {
            Some('.') => at += 1,
            Some(c) if c == until => return Ok((parts, at)),
            _ => return Err(at),
        }
    }
}

/// Between single quotes, a backslash is only a backslash.
fn string(text: &str, at: usize) -> Result<(String, usize), Wrong> {
    if !text[at..].starts_with('\'') {
        return quoted(text, at);
    }
    let end = at + 1 + text[at + 1..].find('\'').ok_or(at)?;
    Ok((text[at + 1..end].to_owned(), end + 1))
}

/// Nothing for lists and other things that aren't one value.
fn value(text: &str, at: usize) -> Result<(Option<ConfigValue>, usize), Wrong> {
    let rest = &text[at..];
    for quotes in ["\"\"\"", "'''"] {
        if let Some(inside) = rest.strip_prefix(quotes) {
            return Ok((None, at + 3 + long_end(inside, quotes).ok_or(at)?));
        }
    }
    match rest.chars().next().ok_or(at)? {
        '"' | '\'' => string(text, at).map(|(s, end)| (Some(ConfigValue::Text(s)), end)),
        '[' | '{' => {
            let mut depth = 0;
            let mut i = at;
            while let Some(c) = text[i..].chars().next() {
                match c {
                    '[' | '{' => depth += 1,
                    ']' | '}' => depth -= 1,
                    '#' => i += text[i..].find('\n').ok_or(at)?,
                    '"' | '\'' => {
                        i = value(text, i)?.1;
                        continue;
                    }
                    _ => {}
                }
                i += if c == '#' { 0 } else { c.len_utf8() };
                if depth == 0 {
                    return Ok((None, i));
                }
            }
            Err(at)
        }
        _ => {
            let end = rest.find(['\n', '#']).unwrap_or(rest.len());
            let token = rest[..end].trim_end();
            Ok((bare(token), at + token.len()))
        }
    }
}

fn long_end(inside: &str, quotes: &str) -> Option<usize> {
    let mut at = 0;
    loop {
        let rest = &inside[at..];
        if rest.starts_with(quotes) {
            // Up to two more quotes can still be part of the text.
            let more = rest.chars().take_while(|c| quotes.starts_with(*c)).count();
            return Some(at + more.min(5));
        }
        let mut chars = rest.chars();
        let c = chars.next()?;
        at += c.len_utf8();
        if c == '\\' && quotes.starts_with('"') {
            at += chars.next()?.len_utf8();
        }
    }
}
