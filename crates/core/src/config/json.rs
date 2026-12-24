//! JSON, and the looser kinds of it that mods use: with comments, names without
//! quotes and a comma at the end.

use super::{ConfigValue, Contents, Wrong, bare, quoted, setting};

/// No real file goes this deep.
const MAX_DEPTH: usize = 64;

struct Reader<'a> {
    text: &'a str,
    at: usize,
    found: Contents,
    name: Vec<String>,
    /// Comments since the last value.
    comment: Vec<String>,
    /// The setting on this line, which a comment behind it is about.
    on_line: Option<usize>,
}

pub fn read(text: &str) -> Result<Contents, Wrong> {
    let mut reader = Reader {
        text,
        at: if text.starts_with('\u{feff}') { 3 } else { 0 },
        found: Contents::default(),
        name: Vec::new(),
        comment: Vec::new(),
        on_line: None,
    };
    reader.space()?;
    reader.value(false)?;
    reader.space()?;
    if reader.at < text.len() {
        return Err(reader.at);
    }
    Ok(reader.found)
}

impl Reader<'_> {
    fn next(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    fn take(&mut self, wanted: char) -> bool {
        let found = self.next() == Some(wanted);
        if found {
            self.at += wanted.len_utf8();
        }
        found
    }

    /// Skips spaces, and keeps the comments between them.
    fn space(&mut self) -> Result<(), Wrong> {
        loop {
            let rest = &self.text[self.at..];
            if rest.starts_with("//") {
                let end = rest.find('\n').unwrap_or(rest.len());
                self.note(&rest[2..end]);
                self.at += end;
            } else if rest.starts_with("/*") {
                let end = rest.find("*/").ok_or(self.at)?;
                let inside = rest[2..end].to_owned();
                for line in inside.lines() {
                    self.note(line.trim().trim_start_matches('*'));
                }
                self.at += end + 2;
            } else {
                match rest.chars().next() {
                    Some(c) if c.is_whitespace() => {
                        if c == '\n' {
                            self.on_line = None;
                        }
                        self.at += c.len_utf8();
                    }
                    _ => return Ok(()),
                }
            }
        }
    }

    fn note(&mut self, line: &str) {
        let line = line.trim();
        match self.on_line {
            Some(i) => {
                let about = &mut self.found.settings[i].about;
                if !about.is_empty() {
                    about.push('\n');
                }
                about.push_str(line);
            }
            None => self.comment.push(line.to_owned()),
        }
    }

    fn token(&mut self) -> &str {
        let start = self.at;
        let rest = &self.text[start..];
        let inside = |c: char| c.is_alphanumeric() || "_$+-.".contains(c);
        self.at += rest.find(|c| !inside(c)).unwrap_or(rest.len());
        &self.text[start..self.at]
    }

    fn value(&mut self, in_list: bool) -> Result<(), Wrong> {
        let start = self.at;
        if self.name.len() > MAX_DEPTH {
            return Err(start);
        }
        let comment = std::mem::take(&mut self.comment);
        let value = match self.next().ok_or(start)? {
            '{' => return self.object(),
            '[' => return self.list(),
            '"' | '\'' => {
                let (text, end) = quoted(self.text, start)?;
                self.at = end;
                ConfigValue::Text(text)
            }
            _ => {
                let token = self.token().to_owned();
                let hex = token.trim_start_matches(['-', '+']).to_lowercase();
                match bare(&token) {
                    Some(value) => value,
                    None if token == "null" || hex.starts_with("0x") => {
                        self.found.more = true;
                        return Ok(());
                    }
                    None if ["infinity", "nan"].contains(&hex.as_str()) => {
                        self.found.more = true;
                        return Ok(());
                    }
                    None => return Err(start),
                }
            }
        };
        if in_list || self.name.is_empty() {
            self.found.more = true;
            return Ok(());
        }
        let name = self.name.clone();
        let made = setting(name, value, &comment, start..self.at);
        self.found.settings.push(made);
        self.on_line = Some(self.found.settings.len() - 1);
        Ok(())
    }

    fn object(&mut self) -> Result<(), Wrong> {
        self.at += 1;
        loop {
            self.space()?;
            if self.take('}') {
                self.comment.clear();
                return Ok(());
            }
            let start = self.at;
            let key = match self.next().ok_or(start)? {
                '"' | '\'' => {
                    let (key, end) = quoted(self.text, start)?;
                    self.at = end;
                    key
                }
                _ => self.token().to_owned(),
            };
            let comment = std::mem::take(&mut self.comment);
            self.space()?;
            if self.at == start || !self.take(':') {
                return Err(self.at);
            }
            self.space()?;
            self.comment.splice(0..0, comment);
            self.name.push(key);
            self.value(false)?;
            self.name.pop();
            self.space()?;
            if !self.take(',') && self.next() != Some('}') {
                return Err(self.at);
            }
        }
    }

    fn list(&mut self) -> Result<(), Wrong> {
        self.at += 1;
        self.found.more = true;
        for i in 1.. {
            self.space()?;
            if self.take(']') {
                break;
            }
            self.name.push(i.to_string());
            self.value(true)?;
            self.name.pop();
            self.space()?;
            if !self.take(',') && self.next() != Some(']') {
                return Err(self.at);
            }
        }
        self.comment.clear();
        Ok(())
    }
}
