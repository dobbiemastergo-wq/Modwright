//! What the game, its mods and data packs say about advancements, and the names
//! they give to things such as game rules. That is all in their zips.

use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek},
    path::Path,
};

use serde::Serialize;
use serde_json::Value;
use zip::ZipArchive;

const MAX_BYTES: u64 = 8 * 1024 * 1024;
/// More than any mod has. It keeps a strange zip from taking forever.
const MAX_ADVANCEMENTS: usize = 5000;
const MAX_DEPTH: usize = 100;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Advancement {
    pub title: String,
    pub description: String,
    pub done: bool,
    /// Seconds since 1970.
    pub done_at: Option<i64>,
}

/// One of the tabs on the game's own screen of advancements.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct AdvancementTab {
    pub name: String,
    /// Those that are done, the last one first, and then the others.
    pub advancements: Vec<Advancement>,
}

/// What a player did, by the id of the advancement: when it was finished, or
/// nothing if that isn't known.
pub type Finished = HashMap<String, Option<i64>>;

struct Known {
    title: Value,
    description: Value,
    parent: Option<String>,
    /// The game doesn't show these before they are done, or they only exist
    /// together with another mod.
    secret: bool,
}

#[derive(Default)]
pub struct GameTexts {
    names: HashMap<String, String>,
    known: HashMap<String, Known>,
}

impl GameTexts {
    /// Adds what is in the game's file, a mod or a data pack. Something that can't
    /// be read is skipped, because the rest is still useful.
    pub fn add(&mut self, file: &Path) {
        if let Some(mut zip) = File::open(file).ok().and_then(|f| ZipArchive::new(f).ok()) {
            self.add_zip(&mut zip);
        }
    }

    fn add_zip<R: Read + Seek>(&mut self, zip: &mut ZipArchive<R>) {
        let names = zip.file_names().filter_map(|n| Some(n.ok()?.into_owned()));
        let (mut languages, mut advancements) = (Vec::new(), Vec::new());
        for name in names {
            if name.starts_with("assets/") && name.ends_with("/lang/en_us.json") {
                languages.push(name);
            } else if let Some(id) = advancement_id(&name) {
                advancements.push((name, id));
            }
        }
        for name in languages {
            let Some(Value::Object(all)) = json(zip, &name) else {
                continue;
            };
            let texts = all.into_iter().filter_map(|(key, text)| match text {
                Value::String(text) => Some((key, text)),
                _ => None,
            });
            self.names.extend(texts);
        }
        for (name, id) in advancements.into_iter().take(MAX_ADVANCEMENTS) {
            let Some(mut data) = json(zip, &name) else {
                continue;
            };
            let display = data["display"].take();
            if display.is_null() {
                continue;
            }
            let conditional = [
                "conditions",
                "neoforge:conditions",
                "fabric:load_conditions",
            ]
            .iter()
            .any(|key| data.get(key).is_some());
            let known = Known {
                title: display["title"].clone(),
                description: display["description"].clone(),
                parent: data["parent"].as_str().map(with_namespace),
                secret: conditional || display["hidden"] == true,
            };
            self.known.insert(id, known);
        }
    }

    pub fn name(&self, key: &str) -> Option<&str> {
        self.names.get(key).map(String::as_str)
    }

    /// Every advancement in its tab, with what this player finished.
    pub fn tabs(&self, finished: &Finished) -> Vec<AdvancementTab> {
        let mut tabs: HashMap<&str, Vec<Advancement>> = HashMap::new();
        for (id, known) in &self.known {
            let done = finished.get(id);
            let title = self.text(&known.title, 0);
            if (known.secret && done.is_none()) || title.trim().is_empty() {
                continue;
            }
            tabs.entry(self.root(id)).or_default().push(Advancement {
                title,
                description: self.text(&known.description, 0),
                done: done.is_some(),
                done_at: done.copied().flatten(),
            });
        }
        let mut tabs: Vec<_> = tabs.into_iter().collect();
        // The game's own come first.
        tabs.sort_by_key(|(root, _)| (!root.starts_with("minecraft:"), root.to_string()));
        tabs.into_iter()
            .map(|(root, mut advancements)| {
                advancements.sort_by(|a, b| {
                    let key = |x: &Advancement| (!x.done, std::cmp::Reverse(x.done_at));
                    key(a).cmp(&key(b)).then_with(|| a.title.cmp(&b.title))
                });
                AdvancementTab {
                    name: self.text(&self.known[root].title, 0),
                    advancements,
                }
            })
            .collect()
    }

    fn root<'a>(&'a self, id: &'a str) -> &'a str {
        let mut at = id;
        for _ in 0..MAX_DEPTH {
            let parent = self.known.get(at).and_then(|k| k.parent.as_deref());
            match parent.filter(|parent| self.known.contains_key(*parent)) {
                Some(parent) => at = parent,
                None => break,
            }
        }
        at
    }

    /// The game's texts can be plain, the key of a translation, or have parts.
    fn text(&self, value: &Value, depth: usize) -> String {
        if depth > MAX_DEPTH {
            return String::new();
        }
        let all = |parts: &Vec<Value>| -> String {
            parts.iter().map(|p| self.text(p, depth + 1)).collect()
        };
        match value {
            Value::String(text) => text.clone(),
            Value::Array(parts) => all(parts),
            Value::Object(text) => {
                let own = if let Some(key) = text.get("translate").and_then(Value::as_str) {
                    let fallback = text.get("fallback").and_then(Value::as_str);
                    self.name(key).or(fallback).unwrap_or(key)
                } else {
                    text.get("text").and_then(Value::as_str).unwrap_or_default()
                };
                let extra = text.get("extra").and_then(Value::as_array);
                own.to_owned() + &extra.map(all).unwrap_or_default()
            }
            _ => String::new(),
        }
    }
}

/// `minecraft:story/root` for `data/minecraft/advancement/story/root.json`. The
/// folder had an s at the end before Minecraft 1.21. The many that only unlock a
/// recipe are left out.
fn advancement_id(path: &str) -> Option<String> {
    let (namespace, rest) = path.strip_prefix("data/")?.split_once('/')?;
    let rest = rest.strip_prefix("advancement")?;
    let rest = rest.strip_prefix('s').unwrap_or(rest).strip_prefix('/')?;
    let name = rest.strip_suffix(".json")?;
    let recipe = name.starts_with("recipes/") || name.contains("/recipes/");
    (!recipe).then(|| format!("{namespace}:{name}"))
}

fn with_namespace(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}

fn json<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str) -> Option<Value> {
    let mut data = Vec::new();
    let entry = zip.by_name(name).ok()?;
    entry.take(MAX_BYTES).read_to_end(&mut data).ok()?;
    serde_json::from_slice(&data).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_which_files_are_advancements() {
        let id = |path| advancement_id(path);
        let story = Some("minecraft:story/root".to_owned());
        assert_eq!(id("data/minecraft/advancement/story/root.json"), story);
        assert_eq!(id("data/minecraft/advancements/story/root.json"), story);
        for other in [
            "data/minecraft/advancement/recipes/food/bread.json",
            "data/create/advancement/a/recipes/b.json",
            "data/minecraft/recipe/bread.json",
            "assets/minecraft/advancements/x.json",
            "data/minecraft/advancement/story/root.txt",
        ] {
            assert_eq!(id(other), None, "{other}");
        }
    }
}
