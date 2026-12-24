//! Reads what a mod file says about itself: which mods are in it, what they need
//! and what they clash with.

use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{Cursor, Read, Seek},
    path::Path,
};

use serde_json::Value;
use sha2::{Digest, Sha512};
use zip::ZipArchive;

use crate::{Loader, Result, versions::Range};

const QUILT: &str = "quilt.mod.json";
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

/// Which game the file would be used in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Player,
    Server,
}

#[derive(Debug, Clone)]
pub struct Rule {
    pub kind: RuleKind,
    pub target: String,
    pub range: Range,
    /// The rule doesn't count when one of these is there.
    pub unless: Vec<(String, Range)>,
}

#[derive(Debug, Clone)]
pub struct Mod {
    pub id: String,
    pub name: String,
    /// Nothing when the file doesn't really say.
    pub version: Option<String>,
    /// Other ids this mod answers to, with the version it has under that id.
    pub provides: Vec<(String, Option<String>)>,
    pub rules: Vec<Rule>,
    /// Whether it is packed inside another mod.
    pub nested: bool,
}

impl Mod {
    pub fn answers_to(&self, id: &str) -> bool {
        self.id == id || self.provides.iter().any(|(other, _)| other == id)
    }
}

/// Lists the mods in a file, for a player's game (not a server). Empty when the
/// file has nothing this loader understands, as with plain libraries.
pub fn read(path: &Path, loader: Loader) -> Result<Vec<Mod>> {
    read_for(Side::Player, path, loader)
}

/// Only the mod that the file itself is, without looking at mods inside it.
pub fn read_own(path: &Path, loader: Loader) -> Result<Option<Mod>> {
    let mut mods = Vec::new();
    let mut zip = ZipArchive::new(File::open(path)?)?;
    read_info(&mut zip, loader, Side::Player, 0, &mut mods);
    Ok(mods.into_iter().next())
}

/// The same for either side. Mods that say they are only for the other side are
/// left out, and so is what they only need there.
pub fn read_for(side: Side, path: &Path, loader: Loader) -> Result<Vec<Mod>> {
    let mut mods = Vec::new();
    read_zip(
        &mut ZipArchive::new(File::open(path)?)?,
        loader,
        side,
        0,
        &mut mods,
    );
    Ok(mods)
}

/// A mod that is packed inside another one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inside {
    pub id: String,
    pub name: String,
    pub sha512: String,
    /// Fabric API is made of dozens of small mods, and many mods carry a few of them.
    pub is_fabric_api: bool,
}

/// Lists the mods inside a file that a player would call a mod. Not the plain code
/// libraries, and not the parts that a mod itself is made of.
pub fn inside<R: Read + Seek>(zip: &mut ZipArchive<R>, loader: Loader) -> Vec<Inside> {
    let mut own = Vec::new();
    let nested = read_info(zip, loader, Side::Player, 0, &mut own);
    let mut found = Vec::new();
    look_inside(zip, loader, nested, 1, &mut found);

    let mut seen: HashSet<String> = own.into_iter().map(|m| m.id).collect();
    let mut ids = seen.clone();
    ids.extend(found.iter().map(|(inside, _)| inside.id.clone()));
    let is_part = |parent: &Option<String>| parent.as_ref().is_some_and(|p| ids.contains(p));
    found
        .into_iter()
        .filter(|(_, parent)| !is_part(parent))
        .map(|(inside, _)| inside)
        .filter(|inside| seen.insert(inside.id.clone()))
        .collect()
}

/// Also gives the id of the mod that each says it is a part of.
fn look_inside<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    loader: Loader,
    nested: Vec<String>,
    depth: usize,
    found: &mut Vec<(Inside, Option<String>)>,
) {
    for name in nested {
        let Some(data) = bytes(zip, &name, MAX_NESTED_BYTES) else {
            continue;
        };
        let sha512 = hex::encode(Sha512::digest(&data));
        let Ok(mut inner) = ZipArchive::new(Cursor::new(data)) else {
            continue;
        };
        let mut mods = Vec::new();
        let more = read_info(&mut inner, loader, Side::Player, depth, &mut mods);
        let custom = json(&mut inner, "fabric.mod.json").map(|mut j| j["custom"].take());
        let custom = custom.unwrap_or_default();
        // Fabric's tools make a mod out of every library.
        if custom["fabric-loom:generated"] != true
            && let Some(own) = mods.into_iter().next()
        {
            let is_fabric_api = !custom["fabric-api:module-lifecycle"].is_null()
                || own.name.starts_with("Forgified Fabric ");
            let parent = &custom["modmenu"]["parent"];
            // A parent with a name is only a name for the group.
            let group = parent["id"].as_str().zip(parent["name"].as_str());
            let (id, name) = match group {
                Some((id, name)) => (id.to_owned(), name.to_owned()),
                None => (own.id, own.name),
            };
            let parent = parent.as_str().or(parent["id"].as_str());
            let parent = parent.filter(|_| group.is_none()).map(str::to_owned);
            let inside = Inside {
                id,
                name,
                sha512,
                is_fabric_api,
            };
            found.push((inside, parent));
        }
        if depth < MAX_DEPTH {
            look_inside(&mut inner, loader, more, depth + 1, found);
        }
    }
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
    side: Side,
    depth: usize,
    mods: &mut Vec<Mod>,
) {
    let nested = read_info(zip, loader, side, depth, mods);
    if depth == MAX_DEPTH {
        return;
    }
    for name in nested {
        if let Some(mut inner) = open_nested(zip, &name) {
            read_zip(&mut inner, loader, side, depth + 1, mods);
        }
    }
}

/// Returns the files nested in this one.
fn read_info<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    loader: Loader,
    side: Side,
    depth: usize,
    mods: &mut Vec<Mod>,
) -> Vec<String> {
    match loader {
        Loader::Fabric => read_fabric(zip, side, depth, mods),
        // Quilt only looks at the Fabric file of mods that don't have its own.
        Loader::Quilt if zip.index_for_name(QUILT).is_some() => read_quilt(zip, side, depth, mods),
        Loader::Quilt => read_fabric(zip, side, depth, mods),
        Loader::NeoForge => read_forge(
            zip,
            &["META-INF/neoforge.mods.toml", "META-INF/mods.toml"],
            side,
            depth,
            mods,
        ),
        Loader::Forge => read_forge(zip, &["META-INF/mods.toml"], side, depth, mods),
        Loader::Vanilla => Vec::new(),
    }
}

fn json<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str) -> Option<Value> {
    // The loaders accept line breaks inside texts, which JSON itself doesn't.
    let text = text(zip, name)?.replace(|c: char| c.is_control(), " ");
    serde_json::from_str(&text).ok()
}

/// Returns the files nested in this one.
fn read_fabric<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    side: Side,
    depth: usize,
    mods: &mut Vec<Mod>,
) -> Vec<String> {
    let Some(json) = json(zip, "fabric.mod.json") else {
        return Vec::new();
    };
    let Some(id) = json["id"].as_str() else {
        return Vec::new();
    };
    let other = match side {
        Side::Player => "server",
        Side::Server => "client",
    };
    if json["environment"] == other {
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
                unless: Vec::new(),
            });
        }
    }
    let version = json["version"].as_str().and_then(real_version);
    let provides = strings(&json["provides"]).into_iter();
    mods.push(Mod {
        id: id.to_owned(),
        name: json["name"].as_str().unwrap_or(id).to_owned(),
        provides: provides.map(|id| (id, version.clone())).collect(),
        version,
        rules,
        nested: depth > 0,
    });
    let jars = json["jars"].as_array().into_iter().flatten();
    jars.filter_map(|j| Some(j["file"].as_str()?.to_owned()))
        .collect()
}

/// Follows <https://github.com/QuiltMC/rfcs/blob/main/specification/0002-quilt.mod.json.md>
fn read_quilt<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    side: Side,
    depth: usize,
    mods: &mut Vec<Mod>,
) -> Vec<String> {
    let Some(json) = json(zip, QUILT) else {
        return Vec::new();
    };
    let info = &json["quilt_loader"];
    let Some(id) = info["id"].as_str() else {
        return Vec::new();
    };
    if json["minecraft"]["environment"] == quilt_other(side) {
        return Vec::new();
    }
    let version = info["version"].as_str().and_then(real_version);
    let mut provides = Vec::new();
    for entry in list(&info["provides"]) {
        if let Some(id) = quilt_id(entry) {
            let own = entry["version"].as_str().map(real_version);
            provides.push((id, own.unwrap_or_else(|| version.clone())));
        }
    }
    let needs = list(&info["depends"]).iter();
    let mut rules: Vec<Rule> = needs
        .filter_map(|entry| match entry {
            // Any one of a list is enough.
            Value::Array(any) => {
                let mut rule = quilt_rule(any.first()?, RuleKind::Needs, side)?;
                rule.unless.extend(any[1..].iter().flat_map(quilt_targets));
                Some(rule)
            }
            one => quilt_rule(one, RuleKind::Needs, side),
        })
        .collect();
    // A list in "breaks" only counts when all of it is there. That is too rare to
    // support, and `quilt_rule` skips it.
    let breaks = list(&info["breaks"]).iter();
    rules.extend(breaks.filter_map(|entry| quilt_rule(entry, RuleKind::Breaks, side)));

    mods.push(Mod {
        id: id.to_owned(),
        name: info["metadata"]["name"].as_str().unwrap_or(id).to_owned(),
        version,
        provides,
        rules,
        nested: depth > 0,
    });
    strings(&info["jars"])
}

/// Quilt's name for the side that doesn't matter now.
fn quilt_other(side: Side) -> &'static str {
    match side {
        Side::Player => "dedicated_server",
        Side::Server => "client",
    }
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

/// Ids are `modid` or `maven.group:modid`, by themselves or in an object.
fn quilt_id(entry: &Value) -> Option<String> {
    let id = entry.as_str().or(entry["id"].as_str())?;
    id.rsplit(':').next().map(str::to_owned)
}

fn quilt_rule(entry: &Value, kind: RuleKind, side: Side) -> Option<Rule> {
    if entry["environment"] == quilt_other(side) {
        return None;
    }
    let optional = kind == RuleKind::Needs && entry["optional"] == true;
    Some(Rule {
        kind: if optional {
            RuleKind::NeedsIfPresent
        } else {
            kind
        },
        target: quilt_id(entry)?,
        range: Range::Fabric(quilt_versions(&entry["versions"])),
        unless: quilt_targets(&entry["unless"]),
    })
}

fn quilt_targets(entry: &Value) -> Vec<(String, Range)> {
    if let Value::Array(any) = entry {
        return any.iter().flat_map(quilt_targets).collect();
    }
    let range = Range::Fabric(quilt_versions(&entry["versions"]));
    quilt_id(entry).map(|id| (id, range)).into_iter().collect()
}

/// Rewrites Quilt's versions as Fabric predicates, of which one has to match.
fn quilt_versions(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => {
            let terms = text.split_whitespace().map(|term| {
                let bare = term.starts_with(|c: char| c.is_ascii_alphanumeric());
                // To Quilt, a bare version also means later ones that should work.
                if bare && !term.ends_with(".x") {
                    format!("^{term}")
                } else {
                    term.to_owned()
                }
            });
            vec![terms.collect::<Vec<_>>().join(" ")]
        }
        Value::Array(any) => any.iter().flat_map(quilt_versions).collect(),
        Value::Object(object) => match object.get("all") {
            Some(all) => list(all).iter().fold(vec![String::new()], |sets, next| {
                let next = quilt_versions(next);
                let join = |a: &String, b: &String| format!("{a} {b}").trim().to_owned();
                let pairs = sets
                    .iter()
                    .flat_map(|a| next.iter().map(move |b| join(a, b)));
                pairs.collect()
            }),
            None => quilt_versions(object.get("any").unwrap_or(&Value::Null)),
        },
        _ => Vec::new(),
    }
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
    side: Side,
    depth: usize,
    mods: &mut Vec<Mod>,
) -> Vec<String> {
    let file = names.iter().find_map(|name| text(zip, name));
    if let Some(info) = file.and_then(|t| t.parse::<toml::Table>().ok()) {
        let players_only = info.get("clientSideOnly").and_then(|v| v.as_bool()) == Some(true);
        if players_only && side == Side::Server {
            return Vec::new();
        }
        let manifest = text(zip, "META-INF/MANIFEST.MF").unwrap_or_default();
        let mut rules = forge_rules(&info, side);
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

fn forge_rules(info: &toml::Table, side: Side) -> HashMap<String, Vec<Rule>> {
    let mut all = HashMap::new();
    let other = match side {
        Side::Player => "server",
        Side::Server => "client",
    };
    let tables = info.get("dependencies").and_then(|d| d.as_table());
    for (owner, list) in tables.into_iter().flatten() {
        let mut rules = Vec::new();
        for entry in list.as_array().into_iter().flatten() {
            let get = |key: &str| entry.get(key).and_then(|v| v.as_str());
            let Some(target) = get("modId") else {
                continue;
            };
            if get("side").is_some_and(|s| s.eq_ignore_ascii_case(other)) {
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
                unless: Vec::new(),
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
