//! Reads what a mod file says about itself: which mods are in it, what they need
//! and what they clash with.

use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{Cursor, Read, Seek},
    path::Path,
};

use serde_json::Value;
use zip::ZipArchive;

use crate::{Loader, Result, versions::Range};

const MAX_TEXT_BYTES: u64 = 4 * 1024 * 1024;
const MAX_NESTED_BYTES: u64 = 256 * 1024 * 1024;
/// Mods can carry other mods inside them, which can carry more.
const MAX_DEPTH: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuleKind {
    /// The game doesn't start without it.
    Needs,
    /// It may be missing, but if it is there the version has to be right.
    NeedsIfPresent,
    /// The game doesn't start with it.
    Breaks,
    /// Starts, but is known to have problems with it.
    Discourages,
}

#[derive(Debug, Clone)]
pub struct Rule {
    pub kind: RuleKind,
    pub target: String,
    pub range: Range,
}

#[derive(Debug, Clone)]
pub struct Mod {
    pub id: String,
    pub name: String,
    /// Nothing when the file doesn't really say.
    pub version: Option<String>,
    /// Other ids this mod answers to.
    pub provides: Vec<String>,
    pub rules: Vec<Rule>,
    /// Whether it is packed inside another mod.
    pub nested: bool,
}

/// Lists the mods in a file, for a player's game (not a server). Empty when the
/// file has nothing this loader understands, as with plain libraries.
pub fn read(path: &Path, loader: Loader) -> Result<Vec<Mod>> {
    let mut mods = Vec::new();
    read_zip(
        &mut ZipArchive::new(File::open(path)?)?,
        loader,
        0,
        &mut mods,
    );
    Ok(mods)
}

/// Finds which of these classes (`com/example/Thing.class`) are in a file.
pub fn find_classes(path: &Path, wanted: &HashSet<String>) -> Result<HashSet<String>> {
    let mut found = HashSet::new();
    let mut zip = ZipArchive::new(File::open(path)?)?;
    find_in_zip(&mut zip, wanted, 0, &mut found);
    Ok(found)
}

fn find_in_zip<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    wanted: &HashSet<String>,
    depth: usize,
    found: &mut HashSet<String>,
) {
    let has = |name: &&String| zip.index_for_name(name).is_some();
    found.extend(wanted.iter().filter(has).cloned());
    if depth == MAX_DEPTH {
        return;
    }
    let names: Vec<String> = zip
        .file_names()
        .filter_map(|n| Some(n.ok()?.into_owned()))
        .filter(|n| n.starts_with("META-INF/") && n.ends_with(".jar"))
        .collect();
    for name in names {
        if let Some(mut inner) = open_nested(zip, &name) {
            find_in_zip(&mut inner, wanted, depth + 1, found);
        }
    }
}

fn open_nested<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    name: &str,
) -> Option<ZipArchive<Cursor<Vec<u8>>>> {
    ZipArchive::new(Cursor::new(bytes(zip, name, MAX_NESTED_BYTES)?)).ok()
}

fn bytes<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str, limit: u64) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    let entry = zip.by_name(name).ok()?;
    entry.take(limit + 1).read_to_end(&mut data).ok()?;
    (data.len() as u64 <= limit).then_some(data)
}

fn text<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str) -> Option<String> {
    let data = bytes(zip, name, MAX_TEXT_BYTES)?;
    let text = String::from_utf8_lossy(&data);
    Some(text.trim_start_matches('\u{feff}').to_owned())
}

/// A file inside a file that can't be read is skipped, as the outer mod's own
/// rules are still worth knowing.
fn read_zip<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    loader: Loader,
    depth: usize,
    mods: &mut Vec<Mod>,
) {
    let nested = match loader {
        Loader::Fabric | Loader::Quilt => read_fabric(zip, depth, mods),
        Loader::NeoForge => read_forge(
            zip,
            &["META-INF/neoforge.mods.toml", "META-INF/mods.toml"],
            depth,
            mods,
        ),
        Loader::Forge => read_forge(zip, &["META-INF/mods.toml"], depth, mods),
    };
    if depth == MAX_DEPTH {
        return;
    }
    for name in nested {
        if let Some(mut inner) = open_nested(zip, &name) {
            read_zip(&mut inner, loader, depth + 1, mods);
        }
    }
}

/// Returns the files nested in this one.
fn read_fabric<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    depth: usize,
    mods: &mut Vec<Mod>,
) -> Vec<String> {
    let Some(text) = text(zip, "fabric.mod.json") else {
        return Vec::new();
    };
    // Fabric accepts line breaks inside texts, which JSON itself doesn't.
    let text = text.replace(|c: char| c.is_control(), " ");
    let Ok(json) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    let Some(id) = json["id"].as_str() else {
        return Vec::new();
    };
    if json["environment"] == "server" {
        return Vec::new();
    }
    let mut rules = Vec::new();
    for (key, kind) in [
        ("depends", RuleKind::Needs),
        ("breaks", RuleKind::Breaks),
        ("conflicts", RuleKind::Discourages),
    ] {
        for (target, range) in json[key].as_object().into_iter().flatten() {
            rules.push(Rule {
                kind,
                target: target.clone(),
                range: Range::Fabric(strings(range)),
            });
        }
    }
    mods.push(Mod {
        id: id.to_owned(),
        name: json["name"].as_str().unwrap_or(id).to_owned(),
        version: json["version"].as_str().and_then(real_version),
        provides: strings(&json["provides"]),
        rules,
        nested: depth > 0,
    });
    let jars = json["jars"].as_array().into_iter().flatten();
    jars.filter_map(|j| Some(j["file"].as_str()?.to_owned()))
        .collect()
}

fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::String(one) => vec![one.clone()],
        Value::Array(many) => many
            .iter()
            .filter_map(|v| Some(v.as_str()?.to_owned()))
            .collect(),
        _ => Vec::new(),
    }
}

fn real_version(text: &str) -> Option<String> {
    (!text.contains("${") && text != "0.0NONE").then(|| text.to_owned())
}

fn read_forge<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    names: &[&str],
    depth: usize,
    mods: &mut Vec<Mod>,
) -> Vec<String> {
    let file = names.iter().find_map(|name| text(zip, name));
    if let Some(info) = file.and_then(|t| t.parse::<toml::Table>().ok()) {
        let manifest = text(zip, "META-INF/MANIFEST.MF").unwrap_or_default();
        let mut rules = forge_rules(&info);
        let list = info.get("mods").and_then(|m| m.as_array());
        for entry in list.into_iter().flatten() {
            let get = |key: &str| entry.get(key).and_then(|v| v.as_str());
            let Some(id) = get("modId") else {
                continue;
            };
            let version = match get("version") {
                Some("${file.jarVersion}") => manifest_version(&manifest),
                Some(version) => real_version(version),
                None => Some("1".to_owned()),
            };
            mods.push(Mod {
                id: id.to_owned(),
                name: get("displayName").unwrap_or(id).to_owned(),
                version,
                provides: Vec::new(),
                rules: rules.remove(id).unwrap_or_default(),
                nested: depth > 0,
            });
        }
    }
    // Plain libraries can carry mods too, so this is read either way.
    let nested = text(zip, "META-INF/jarjar/metadata.json");
    let nested: Value = nested
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let jars = nested["jars"].as_array().into_iter().flatten();
    jars.filter_map(|j| Some(j["path"].as_str()?.to_owned()))
        .collect()
}

fn forge_rules(info: &toml::Table) -> HashMap<String, Vec<Rule>> {
    let mut all = HashMap::new();
    let tables = info.get("dependencies").and_then(|d| d.as_table());
    for (owner, list) in tables.into_iter().flatten() {
        let mut rules = Vec::new();
        for entry in list.as_array().into_iter().flatten() {
            let get = |key: &str| entry.get(key).and_then(|v| v.as_str());
            let Some(target) = get("modId") else {
                continue;
            };
            if get("side").is_some_and(|s| s.eq_ignore_ascii_case("server")) {
                continue;
            }
            // Forge has `mandatory`. NeoForge replaced it with `type`.
            let mandatory = entry.get("mandatory").and_then(|m| m.as_bool());
            let kind = match get("type").map(str::to_lowercase).as_deref() {
                Some("optional") => RuleKind::NeedsIfPresent,
                Some("incompatible") => RuleKind::Breaks,
                Some("discouraged") => RuleKind::Discourages,
                None if mandatory == Some(false) => RuleKind::NeedsIfPresent,
                _ => RuleKind::Needs,
            };
            rules.push(Rule {
                kind,
                target: target.to_owned(),
                range: Range::Maven(get("versionRange").unwrap_or_default().to_owned()),
            });
        }
        all.insert(owner.clone(), rules);
    }
    all
}

fn manifest_version(manifest: &str) -> Option<String> {
    let line = manifest
        .lines()
        .find_map(|l| l.strip_prefix("Implementation-Version:"))?;
    real_version(line.trim())
}
