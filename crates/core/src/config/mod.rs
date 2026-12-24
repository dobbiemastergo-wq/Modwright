//! Reads the settings in a mod's own files, and changes one without touching the
//! rest of the file, such as its comments.

use std::{ops::Range, sync::LazyLock};

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

mod json;
mod lines;
mod toml_file;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Toml,
    Properties,
    /// What Forge used before it had TOML. Some mods still do.
    Cfg,
    /// Text that is only shown as it is.
    Plain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
pub enum ConfigValue {
    Switch(bool),
    /// As it is written, because `1.0` and `1` aren't always the same.
    Number(String),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConfigSetting {
    /// The sections it is in, and then its own name.
    pub name: Vec<String>,
    #[serde(flatten)]
    pub value: ConfigValue,
    /// What the file says about it.
    pub about: String,
    /// The only values it can have, if the file says so.
    pub options: Vec<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub default: Option<String>,
    #[serde(skip)]
    at: Range<usize>,
}

#[derive(Debug, Default)]
pub struct Contents {
    pub settings: Vec<ConfigSetting>,
    /// Whether there is more in the file, such as lists.
    pub more: bool,
}

/// The place in a text where it stops making sense.
type Wrong = usize;

impl Format {
    /// Nothing for files that aren't text.
    pub fn of(path: &str) -> Option<Self> {
        let ending = path.rsplit_once('.')?.1.to_lowercase();
        Some(match ending.as_str() {
            "json" | "json5" | "jsonc" => Self::Json,
            "toml" => Self::Toml,
            "properties" => Self::Properties,
            "cfg" => Self::Cfg,
            "txt" | "conf" | "yaml" | "yml" | "ini" | "snbt" => Self::Plain,
            _ => return None,
        })
    }

    /// Finds nothing in a file that is damaged.
    pub fn read(self, text: &str) -> Contents {
        if self.check(text).is_some() {
            return Contents {
                more: true,
                ..Contents::default()
            };
        }
        let mut found = match self {
            Self::Json => json::read(text).unwrap_or_default(),
            Self::Toml => toml_file::read(text).unwrap_or_default(),
            Self::Properties => lines::properties(text),
            Self::Cfg => lines::cfg(text),
            Self::Plain => Contents {
                more: true,
                ..Contents::default()
            },
        };
        // The game uses the last one if something is in there twice.
        let names: Vec<_> = found.settings.iter().map(|s| s.name.clone()).collect();
        let mut at = 0;
        found.settings.retain(|s| {
            at += 1;
            !names[at..].contains(&s.name)
        });
        found
    }

    /// The first line that a mod couldn't read, if there is one.
    pub fn check(self, text: &str) -> Option<usize> {
        let wrong = match self {
            Self::Json => json::read(text).err(),
            Self::Toml => match text.trim_start_matches('\u{feff}').parse::<toml::Table>() {
                Ok(_) => None,
                Err(error) => Some(error.span().map_or(0, |s| s.start)),
            },
            _ => None,
        }?;
        let before = text.bytes().take(wrong);
        Some(before.filter(|b| *b == b'\n').count() + 1)
    }

    /// The text with another value for one setting.
    pub fn change(self, text: &str, setting: &ConfigSetting, to: &ConfigValue) -> Result<String> {
        let raw = self.write(&text[setting.at.clone()], setting, to)?;
        let mut text = text.to_owned();
        text.replace_range(setting.at.clone(), &raw);
        Ok(text)
    }

    fn write(self, old: &str, setting: &ConfigSetting, to: &ConfigValue) -> Result<String> {
        match (&setting.value, to) {
            (ConfigValue::Switch(_), ConfigValue::Switch(on)) => Ok(on.to_string()),
            (ConfigValue::Number(_), ConfigValue::Number(to)) => {
                self.write_number(old, setting, to)
            }
            (ConfigValue::Text(_), ConfigValue::Text(to)) => {
                let is = |o: &String| o.eq_ignore_ascii_case(to);
                if !setting.options.is_empty() && !setting.options.iter().any(is) {
                    return Err(Error::msg(format!(
                        "It can only be {}",
                        setting.options.join(", ")
                    )));
                }
                match self {
                    Self::Json | Self::Toml => Ok(serde_json::to_string(to)?),
                    Self::Properties => Ok(lines::escape(to)),
                    _ if to.contains(['\n', '\r']) => {
                        Err(Error::msg("This has to fit on one line"))
                    }
                    _ => Ok(to.trim().to_owned()),
                }
            }
            _ => Err(Error::msg("That is another kind of setting")),
        }
    }

    fn write_number(self, old: &str, setting: &ConfigSetting, to: &str) -> Result<String> {
        static PLAIN: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?$").expect("a valid pattern")
        });
        // Many players write 0,5.
        let to = to.trim().replace(',', ".");
        let number = to.parse::<f64>().ok().filter(|n| n.is_finite());
        let number = number.ok_or_else(|| Error::msg("That isn't a number"))?;
        let low = setting.min.is_some_and(|min| number < min);
        let high = setting.max.is_some_and(|max| number > max);
        if low || high {
            return Err(Error::msg(match (setting.min, setting.max) {
                (Some(min), Some(max)) => format!("Choose a number from {min} to {max}"),
                (Some(min), None) => format!("Choose {min} or more"),
                (_, max) => format!("Choose {} or less", max.unwrap_or_default()),
            }));
        }
        let mut raw = if PLAIN.is_match(&to) {
            to
        } else {
            number.to_string()
        };
        let whole = |text: &str| !text.contains(['.', 'e', 'E']);
        if !whole(&raw) && whole(old) && matches!(self, Self::Toml | Self::Cfg) {
            return Err(Error::msg("This has to be a whole number"));
        }
        // Some mods can't read a whole number where they wrote another one.
        if whole(&raw) && old.contains('.') {
            raw.push_str(".0");
        }
        Ok(raw)
    }
}

/// Makes a setting from what a file has, and works out what its comment says.
fn setting(
    name: Vec<String>,
    value: ConfigValue,
    comment: &[String],
    at: Range<usize>,
) -> ConfigSetting {
    static HINT: LazyLock<Regex> = LazyLock::new(|| {
        let hint = r"(?i)^\s*(range|allowed values|default(?: value)?)\s*:\s*(.+?)\s*$";
        Regex::new(hint).expect("a valid pattern")
    });
    static FORGE: LazyLock<Regex> = LazyLock::new(|| {
        let hint = r"(?i)\[(?:range: ([^,\]]*))?(?:, )?(?:default: ([^\]]*))?\]\s*$";
        Regex::new(hint).expect("a valid pattern")
    });
    let mut found = ConfigSetting {
        name,
        value,
        about: String::new(),
        options: Vec::new(),
        min: None,
        max: None,
        default: None,
        at,
    };
    let mut about = Vec::new();
    for line in comment {
        let mut line = line.trim().to_owned();
        if let Some(hint) = HINT.captures(&line) {
            let text = hint[2].to_owned();
            match hint[1].to_lowercase().as_str() {
                "range" if found.limit(&text) => continue,
                "allowed values" => {
                    found.options = text.split(',').map(|o| o.trim().to_owned()).collect();
                    continue;
                }
                "range" => {}
                _ => {
                    found.default = Some(text);
                    continue;
                }
            }
        }
        let forge = FORGE.captures(&line).map(|hint| {
            let text = |i| hint.get(i).map(|m| m.as_str().to_owned());
            (hint.get(0).map_or(0, |m| m.start()), text(1), text(2))
        });
        if let Some((start, range, default)) = forge
            && (range.is_some() || default.is_some())
        {
            if let Some(range) = range {
                found.limit(&range);
            }
            found.default = default;
            line.truncate(start);
        }
        let line = line.trim();
        if !line.is_empty() {
            about.push(line.to_owned());
        }
    }
    if !matches!(found.value, ConfigValue::Text(_)) {
        found.options.clear();
    }
    // A list that doesn't have the value itself isn't about this setting.
    if let ConfigValue::Text(now) = &found.value
        && !found.options.iter().any(|o| o.eq_ignore_ascii_case(now))
    {
        found.options.clear();
    }
    found.about = about.join("\n");
    found
}

impl ConfigSetting {
    /// Understands `0 ~ 100`, `> 0` and `< 100`.
    fn limit(&mut self, range: &str) -> bool {
        let number = |text: &str| text.trim().parse::<f64>().ok();
        let range = range.trim();
        let (min, max) = if let Some((min, max)) = range.split_once('~') {
            (number(min), number(max))
        } else if let Some(min) = range.strip_prefix('>') {
            (number(min.trim_start_matches('=')), None)
        } else if let Some(max) = range.strip_prefix('<') {
            (None, number(max.trim_start_matches('=')))
        } else {
            return false;
        };
        (self.min, self.max) = (min, max);
        min.is_some() || max.is_some()
    }
}

/// What a value without quotes is. Nothing for what isn't a switch or a number.
fn bare(token: &str) -> Option<ConfigValue> {
    match token {
        "true" => return Some(ConfigValue::Switch(true)),
        "false" => return Some(ConfigValue::Switch(false)),
        _ => {}
    }
    let is_number = token.starts_with(|c: char| c.is_ascii_digit() || "+-.".contains(c))
        && token.parse::<f64>().is_ok_and(f64::is_finite);
    is_number.then(|| ConfigValue::Number(token.to_owned()))
}

/// Finds the end of a text in quotes that starts here, and what it says.
fn quoted(text: &str, start: usize) -> std::result::Result<(String, usize), Wrong> {
    let mut chars = text[start..].char_indices();
    let quote = chars.next().ok_or(start)?.1;
    let mut out = String::new();
    while let Some((i, c)) = chars.next() {
        match c {
            c if c == quote => return Ok((out, start + i + c.len_utf8())),
            '\n' => return Err(start),
            '\\' => {
                let (_, next) = chars.next().ok_or(start)?;
                match next {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    'u' => {
                        let code = |chars: &mut std::str::CharIndices| {
                            let hex: String = chars.by_ref().take(4).map(|(_, c)| c).collect();
                            u32::from_str_radix(&hex, 16).map_err(|_| start + i)
                        };
                        let mut value = code(&mut chars)?;
                        // Emoji are written as two of these.
                        if (0xd800..0xdc00).contains(&value) {
                            let rest = chars.next().zip(chars.next());
                            if !matches!(rest, Some(((_, '\\'), (_, 'u')))) {
                                return Err(start + i);
                            }
                            let low = code(&mut chars)?;
                            value = 0x10000 + ((value - 0xd800) << 10) + (low & 0x3ff);
                        }
                        out.push(char::from_u32(value).ok_or(start + i)?);
                    }
                    '\n' => {}
                    other => out.push(other),
                }
            }
            c => out.push(c),
        }
    }
    Err(start)
}

#[cfg(test)]
mod tests;
