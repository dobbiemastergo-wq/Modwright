//! Finds the packs that other launchers have on this PC. Nothing of those launchers
//! is ever changed.

use std::{
    cmp::Reverse,
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    Error, Loader, ModrinthApp, Result,
    curseforge::loader_named,
    other_packs::{PRISM, read_name, read_prism},
    paths::safe_file_name,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum App {
    Modrinth,
    CurseForge,
    Prism,
    MultiMc,
    AtLauncher,
    GdLauncher,
}

impl App {
    /// What the launcher itself keeps in a game folder, which isn't copied along.
    pub(crate) fn own_files(self) -> &'static [&'static str] {
        match self {
            App::Modrinth => &[],
            App::GdLauncher => &["config.json"],
            App::CurseForge => &[
                "minecraftinstance.json",
                "manifest.json",
                "modlist.html",
                ".curseclient",
                "profileImage",
            ],
            App::Prism | App::MultiMc => &["mods/.index"],
            App::AtLauncher => &["instance.json", "instance.png"],
        }
    }
}

/// A pack in another launcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppPack {
    pub app: App,
    /// The name of its folder, which no other pack in that launcher has.
    pub folder: String,
    pub name: String,
    pub minecraft: String,
    /// Nothing if it uses a loader Packyard doesn't know.
    pub loader: Option<Loader>,
    #[serde(skip)]
    pub loader_version: Option<String>,
    /// Its game folder.
    #[serde(skip)]
    pub game: PathBuf,
}

/// The folders of the player in which launchers keep their packs.
pub struct OtherApps {
    pub home: PathBuf,
    pub documents: Option<PathBuf>,
    /// `%APPDATA%`.
    pub data: PathBuf,
}

/// What a launcher's own file says about a pack: its name, Minecraft version and
/// loader, and its game folder if that isn't the folder of the pack itself.
type Read = fn(&Path) -> Option<AppPack>;

impl OtherApps {
    /// The packs of every launcher that is on this PC, last played first.
    pub fn packs(&self) -> Result<Vec<AppPack>> {
        // The other launchers can still be read if this one can't.
        let modrinth = ModrinthApp::at(self.data.join("ModrinthApp")).packs();
        let failed = modrinth.as_ref().err().map(ToString::to_string);
        let mut all = modrinth.unwrap_or_default();

        let mut others = Vec::new();
        let mut add = |folders: Vec<PathBuf>, read: Read| {
            let mut seen = HashSet::new();
            for entry in folders.iter().flat_map(|f| fs::read_dir(f).ok()).flatten() {
                let Some(pack) = entry.ok().and_then(|e| read(&e.path())) else {
                    continue;
                };
                if pack.game.is_dir() && seen.insert(pack.folder.to_lowercase()) {
                    others.push(pack);
                }
            }
        };
        add(self.curseforge(), read_curseforge);
        add(self.prism(), |folder| read_multimc(App::Prism, folder));
        add(self.multimc(), |folder| read_multimc(App::MultiMc, folder));
        add(
            vec![self.data.join("ATLauncher").join("instances")],
            read_atlauncher,
        );
        add(self.gdlauncher(), read_gdlauncher);
        add(
            vec![self.data.join("gdlauncher_next").join("instances")],
            read_old_gdlauncher,
        );
        others.sort_by_cached_key(|p| (Reverse(last_played(&p.game)), p.name.to_lowercase()));
        all.extend(others);
        match failed {
            Some(why) if all.is_empty() => Err(Error::Message(why)),
            _ => Ok(all),
        }
    }

    pub fn pack(&self, app: App, folder: &str) -> Result<AppPack> {
        let mut all = self.packs()?.into_iter();
        all.find(|p| p.app == app && p.folder == folder)
            .ok_or_else(|| Error::msg("That pack is no longer there"))
    }

    /// The player can move this folder. Where to is somewhere in the app's settings,
    /// which aren't documented, so every folder in there gets a look.
    fn curseforge(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for name in ["storage.json", "settings.json"] {
            let file = self.data.join("CurseForge").join(name);
            let text = fs::read(file).unwrap_or_default();
            collect_paths(
                &serde_json::from_slice(&text).unwrap_or_default(),
                &mut found,
            );
        }
        found.push(self.home.join("curseforge"));
        found.extend(self.documents.iter().map(|d| d.join("curseforge")));
        let inside = |folder: PathBuf| {
            [
                folder.join("minecraft").join("Instances"),
                folder.join("Instances"),
                folder,
            ]
        };
        found.into_iter().flat_map(inside).collect()
    }

    fn prism(&self) -> Vec<PathBuf> {
        let folder = self.data.join("PrismLauncher");
        instance_folders(&folder, "prismlauncher.cfg")
    }

    /// It has no installer, so these are only the places where people put it.
    fn multimc(&self) -> Vec<PathBuf> {
        let home = &self.home;
        [
            home.join("MultiMC"),
            home.join("Desktop").join("MultiMC"),
            home.join("Downloads").join("MultiMC"),
            home.join("Documents").join("MultiMC"),
            PathBuf::from(r"C:\MultiMC"),
            PathBuf::from(r"C:\Program Files\MultiMC"),
        ]
        .iter()
        .filter(|folder| folder.join("multimc.cfg").is_file())
        .flat_map(|folder| instance_folders(folder, "multimc.cfg"))
        .collect()
    }

    fn gdlauncher(&self) -> Vec<PathBuf> {
        let folder = self.data.join("gdlauncher_carbon");
        let moved = fs::read_to_string(folder.join("runtime_path_override"));
        let moved = moved.ok().map(|text| PathBuf::from(text.trim()));
        let data = moved.filter(|path| path.is_absolute());
        vec![data.unwrap_or(folder.join("data")).join("instances")]
    }
}

/// When the game last ran, going by its log.
fn last_played(game: &Path) -> Option<SystemTime> {
    let log = game.join("logs").join("latest.log");
    fs::metadata(log).and_then(|info| info.modified()).ok()
}

fn collect_paths(value: &Value, found: &mut Vec<PathBuf>) {
    match value {
        // Some of its settings are JSON in a text.
        Value::String(text) if text.starts_with(['{', '[']) => {
            collect_paths(&serde_json::from_str(text).unwrap_or_default(), found);
        }
        Value::String(text) => {
            let path = PathBuf::from(text);
            if path.is_absolute() && path.is_dir() {
                found.push(path);
            }
        }
        Value::Array(all) => all.iter().for_each(|v| collect_paths(v, found)),
        Value::Object(all) => all.values().for_each(|v| collect_paths(v, found)),
        _ => {}
    }
}

/// Where Prism Launcher or MultiMC keeps its packs, which is a setting too.
fn instance_folders(folder: &Path, settings: &str) -> Vec<PathBuf> {
    let text = fs::read_to_string(folder.join(settings)).unwrap_or_default();
    let setting = |name: &str| {
        let line = text.lines().find_map(|l| l.trim().strip_prefix(name))?;
        let value = line.strip_prefix('=')?.trim().trim_matches('"');
        Some(value.replace(r"\\", r"\").replace("\\\"", "\""))
    };
    let main = setting("InstanceDir").filter(|value| !value.is_empty());
    let more: Vec<String> = setting("AdditionalInstanceDirs")
        .and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or_default();
    // A path that isn't complete starts at the launcher's own folder.
    [main.unwrap_or("instances".into())]
        .into_iter()
        .chain(more)
        .map(|path| folder.join(path))
        .collect()
}

fn json(folder: &Path, file: &str) -> Option<Value> {
    serde_json::from_slice(&fs::read(folder.join(file)).ok()?).ok()
}

/// Fills in what the launchers have in common. `loader` is what CurseForge would
/// write, such as `forge-47.2.0`, or nothing for plain Minecraft.
fn describe(
    app: App,
    folder: &Path,
    name: Option<&str>,
    minecraft: &str,
    loader: Option<&str>,
) -> Option<AppPack> {
    let own = folder.file_name()?.to_str()?;
    safe_file_name(own).ok()?;
    // Launchers write it as one text, and the version may be missing.
    let (loader, version) = match loader {
        None => (Some(Loader::Vanilla), None),
        Some(text) => match loader_named(text, minecraft) {
            Some((loader, version)) => (Some(loader), Some(version)),
            None => (None, None),
        },
    };
    let name = name.map(str::trim).filter(|name| !name.is_empty());
    Some(AppPack {
        app,
        folder: own.to_owned(),
        name: name.unwrap_or(own).to_owned(),
        minecraft: minecraft.to_owned(),
        loader,
        loader_version: version.filter(|v| !v.is_empty()).map(str::to_owned),
        game: folder.to_owned(),
    })
}

fn read_curseforge(folder: &Path) -> Option<AppPack> {
    let info = json(folder, "minecraftinstance.json")?;
    describe(
        App::CurseForge,
        folder,
        info["name"].as_str(),
        info["gameVersion"].as_str()?,
        info["baseModLoader"]["name"].as_str(),
    )
}

fn read_multimc(app: App, folder: &Path) -> Option<AppPack> {
    let text = fs::read(folder.join(PRISM)).ok()?;
    let settings = fs::read(folder.join("instance.cfg")).unwrap_or_default();
    let name = read_name(&String::from_utf8_lossy(&settings));
    let games = ["minecraft", ".minecraft"].map(|name| folder.join(name));
    let game = games.into_iter().find(|game| game.is_dir())?;
    // The only pack that says too little is one without a Minecraft version, or
    // with a loader Packyard doesn't have.
    let read = read_prism(&text).ok();
    let (minecraft, loader, version) = read.map_or((String::new(), None, None), |(m, l, v)| {
        (m, Some(l), Some(v).filter(|v| !v.is_empty()))
    });
    Some(AppPack {
        loader,
        loader_version: version,
        game,
        ..describe(app, folder, name.as_deref(), &minecraft, None)?
    })
}

fn read_atlauncher(folder: &Path) -> Option<AppPack> {
    let info = json(folder, "instance.json")?;
    let launcher = &info["launcher"];
    let loader = &launcher["loaderVersion"];
    let loader = loader["type"]
        .as_str()
        .map(|kind| format!("{kind}-{}", loader["version"].as_str().unwrap_or_default()));
    describe(
        App::AtLauncher,
        folder,
        launcher["name"].as_str(),
        info["id"].as_str()?,
        loader.as_deref(),
    )
}

fn read_gdlauncher(folder: &Path) -> Option<AppPack> {
    let info = json(folder, "instance.json")?;
    let version = &info["game_configuration"]["version"];
    let loader = version["modloaders"].get(0).and_then(|loader| {
        let version = loader["version"].as_str().unwrap_or_default();
        Some(format!("{}-{version}", loader["type"].as_str()?))
    });
    Some(AppPack {
        game: folder.join("instance"),
        ..describe(
            App::GdLauncher,
            folder,
            info["name"].as_str(),
            version["release"].as_str()?,
            loader.as_deref(),
        )?
    })
}

/// From before it was rewritten in 2023.
fn read_old_gdlauncher(folder: &Path) -> Option<AppPack> {
    let info = json(folder, "config.json")?;
    let loader = &info["loader"];
    let kind = loader["loaderType"].as_str().filter(|k| *k != "vanilla");
    let version = loader["loaderVersion"].as_str().unwrap_or_default();
    describe(
        App::GdLauncher,
        folder,
        loader["sourceName"].as_str(),
        loader["mcVersion"].as_str()?,
        kind.map(|kind| format!("{kind}-{version}")).as_deref(),
    )
}
