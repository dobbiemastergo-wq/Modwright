//! Makes a server out of a pack: a zip with the mods that work on a server and the
//! settings, to put in any server. For hosting it on this PC, a script that starts
//! it goes in too. The game itself is never in there. The script gets it from
//! Mojang, after whoever runs it has agreed with the EULA.

use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;
use zip::{ZipWriter, write::SimpleFileOptions};

use crate::{
    Api, Error, Loader, Pack, Result,
    api::FIRST_NEOFORGE,
    content::{hash_content, recognise},
    extras::OPTIONS,
    jar::{self, RuleKind, Side},
    kind::OFF,
    loaders::forge::build_number,
    mrpack::SHARED_FOLDERS,
    paths::safe_file_name,
    store::Missing,
};

const START_BAT: &str = include_str!("server_pack/start.bat");
const START_SH: &str = include_str!("server_pack/start.sh");
const HOW_TO: &str = include_str!("server_pack/How to start.txt");
/// Only players see what is in these.
const PLAYER_FOLDERS: [&str; 2] = ["resourcepacks", "shaderpacks"];
/// The same for these extras.
const PLAYER_EXTRAS: [&str; 5] = [
    OPTIONS,
    "optionsof.txt",
    "optionsshaders.txt",
    "screenshots",
    "servers.dat",
];
/// Quilt's installer and loader need at least this, also for older Minecraft.
const QUILT_JAVA: u32 = 17;

/// What there is to say about a server that was just made.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct ServerPack {
    /// Mods that only players need.
    pub left_out: Vec<String>,
    /// Mods that are in it, but that nothing says work on a server.
    pub unsure: Vec<String>,
    /// Files the pack itself is still waiting for.
    pub missing: Vec<String>,
}

/// One mod file.
struct Candidate {
    path: String,
    title: String,
    /// The file itself says that it is only for players.
    players_only: bool,
    /// What Modrinth says about servers.
    server_side: String,
    /// Ids it answers to, and ids it can't do without on a server.
    ids: HashSet<String>,
    needs: HashSet<String>,
}

/// `host` adds what it takes to run the server on this PC.
pub async fn make(
    api: &Api,
    pack: &Pack,
    missing: &[Missing],
    game: &Path,
    extras: &[String],
    host: bool,
    to: &Path,
) -> Result<ServerPack> {
    let candidates = candidates(api, pack, game).await?;
    let stays = choose(&candidates);
    let mut result = ServerPack::default();
    let mut leave = HashSet::new();
    for (mod_file, stays) in candidates.iter().zip(stays) {
        if !stays {
            leave.insert(mod_file.path.to_lowercase());
            result.left_out.push(mod_file.title.clone());
        } else if !["required", "optional"].contains(&mod_file.server_side.as_str()) {
            result.unsure.push(mod_file.title.clone());
        }
    }
    let waiting = missing.iter().filter(|m| m.folder == "mods");
    result.missing = waiting
        .map(|m| m.name.clone().unwrap_or_else(|| m.page.clone()))
        .collect();
    for names in [&mut result.left_out, &mut result.unsure] {
        names.sort_by_key(|name| name.to_lowercase());
    }

    let temp = tempfile_beside(to);
    let jar = temp.with_extension("jar");
    let made = async {
        let mut zip = ZipWriter::new(File::create(&temp)?);
        if host {
            let java = api.server_java(pack).await?;
            let start = api.server_start(pack, &jar).await?;
            add_start(&mut zip, &start, &java, &jar)?;
        }
        let added = add_files(&mut zip, game, extras, &leave)?;
        if added == 0 && !host {
            return Err(Error::msg(
                "This pack has nothing that goes on a server yet",
            ));
        }
        zip.finish()?;
        Ok(fs::rename(&temp, to)?)
    }
    .await;
    let _ = fs::remove_file(&jar);
    if made.is_err() {
        let _ = fs::remove_file(&temp);
    }
    made.map(|()| result)
}

/// Written next to the target first, so a failure never replaces a good file.
fn tempfile_beside(to: &Path) -> std::path::PathBuf {
    let mut name = to.as_os_str().to_owned();
    name.push(".part");
    name.into()
}

async fn candidates(api: &Api, pack: &Pack, game: &Path) -> Result<Vec<Candidate>> {
    let mut hashed = hash_content(game)?;
    hashed.retain(|(path, _)| path.starts_with("mods/") && !path.ends_with(OFF));
    let known = recognise(api, &hashed).await?;
    let ids: Vec<String> = known.iter().map(|(_, v)| v.project_id.clone()).collect();
    let projects = api.projects(&ids).await?;

    let mut all = Vec::new();
    for (path, _) in hashed {
        let on_disk = game.join(&path);
        let on_modrinth = known.iter().find(|(f, _)| f.path == path);
        let listed = pack.files.iter().find(|f| f.path == path);
        let title = listed.or(on_modrinth.map(|(f, _)| f));
        let title = title.map_or(path.clone(), |f| f.title.clone());
        let project = on_modrinth.and_then(|(_, v)| projects.get(&v.project_id));

        let read = |side| jar::read_for(side, &on_disk, pack.loader).unwrap_or_default();
        let (player, server) = (read(Side::Player), read(Side::Server));
        let own = |mods: &[jar::Mod]| mods.iter().any(|m| !m.nested);
        let (mut ids, mut needs) = (HashSet::new(), HashSet::new());
        for m in &server {
            ids.insert(m.id.clone());
            ids.extend(m.provides.iter().map(|(id, _)| id.clone()));
            let required = m.rules.iter().filter(|r| r.kind == RuleKind::Needs);
            needs.extend(required.map(|r| r.target.clone()));
        }
        all.push(Candidate {
            path,
            title,
            players_only: own(&player) && !own(&server),
            server_side: project.map_or(String::new(), |p| p.server_side.clone()),
            ids,
            needs,
        });
    }
    Ok(all)
}

/// Which mods go on the server. Modrinth calls some libraries useless there that
/// other mods can't start without, so those stay.
fn choose(all: &[Candidate]) -> Vec<bool> {
    let mut stays: Vec<bool> = all
        .iter()
        .map(|c| !c.players_only && c.server_side != "unsupported")
        .collect();
    loop {
        let staying = || all.iter().zip(&stays).filter(|(_, s)| **s).map(|(c, _)| c);
        let there: HashSet<&String> = staying().flat_map(|c| &c.ids).collect();
        let needed = staying().flat_map(|c| &c.needs);
        let needed: HashSet<&String> = needed.filter(|id| !there.contains(id)).collect();
        let back = all.iter().zip(&stays).position(|(c, stays)| {
            !stays && !c.players_only && c.ids.iter().any(|id| needed.contains(id))
        });
        match back {
            Some(index) => stays[index] = true,
            None => return stays,
        }
    }
}

/// The Java a server needs.
struct Java {
    /// What the official launcher calls it.
    component: String,
    version: u32,
}

/// How a loader's server is installed and started.
struct Start {
    /// The jar's name in the zip. Minecraft's own server may not be in there.
    jar: Option<&'static str>,
    /// What to run once, and the files that are there when that worked.
    install: Option<(String, &'static [&'static str])>,
    run: Run,
}

enum Run {
    /// A jar with this name.
    Jar(String),
    /// Forge and NeoForge make a script of their own. Before Minecraft 1.17 they
    /// made a jar, whose name starts with this.
    Script(String),
}

impl Api {
    async fn server_java(&self, pack: &Pack) -> Result<Java> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Wanted {
            component: String,
            major_version: u32,
        }
        let details = self.minecraft_details(&pack.minecraft).await?;
        // Very old versions don't say, and use the oldest.
        let mut java = match details.get("javaVersion") {
            Some(wanted) => {
                let wanted: Wanted = serde_json::from_value(wanted.clone())?;
                Java {
                    component: plain(&wanted.component)?.to_owned(),
                    version: wanted.major_version,
                }
            }
            None => Java {
                component: "jre-legacy".into(),
                version: 8,
            },
        };
        if pack.loader == Loader::Quilt && java.version < QUILT_JAVA {
            java = Java {
                component: "java-runtime-gamma".into(),
                version: QUILT_JAVA,
            };
        }
        Ok(java)
    }

    /// Downloads what installs the loader's server.
    async fn server_start(&self, pack: &Pack, to: &Path) -> Result<Start> {
        // These end up in scripts.
        let minecraft = plain(&pack.minecraft)?;
        let version = match pack.loader {
            Loader::Vanilla => "",
            _ => plain(&pack.loader_version)?,
        };
        let installed: &[&str] = &["server-installed.txt"];
        match pack.loader {
            Loader::Fabric => {
                let installer = self
                    .newest_installer(&format!("{}/versions/installer", self.endpoints.fabric))
                    .await?;
                let installer = safe_file_name(&installer.version)?;
                let url = format!(
                    "{}/versions/loader/{minecraft}/{version}/{installer}/server/jar",
                    self.endpoints.fabric
                );
                // Made for this version on request, so there is no hash to check.
                let jar = self.send(self.http.get(url)).await.map_err(|error| {
                    if error.is_not_found() {
                        let what = format!("Fabric {version} has no server for {minecraft}");
                        Error::msg(what)
                    } else {
                        error
                    }
                })?;
                tokio::fs::write(to, jar.bytes().await?).await?;
                Ok(Start {
                    jar: Some("fabric-server.jar"),
                    install: None,
                    run: Run::Jar("fabric-server.jar".into()),
                })
            }
            Loader::Quilt => {
                let installer = self
                    .newest_installer(&format!("{}/versions/installer", self.endpoints.quilt))
                    .await?;
                self.checked_jar(&installer.url, "Quilt's installer", to)
                    .await?;
                Ok(Start {
                    jar: Some("quilt-installer.jar"),
                    install: Some((
                        format!(
                            "java -jar quilt-installer.jar install server {minecraft} {version} \
                             --install-dir=. --download-server"
                        ),
                        &["quilt-server-launch.jar", "server.jar"],
                    )),
                    run: Run::Jar("quilt-server-launch.jar".into()),
                })
            }
            Loader::NeoForge if minecraft != FIRST_NEOFORGE => {
                self.neoforge_installer(version, to).await?;
                Ok(Start {
                    jar: Some("neoforge-installer.jar"),
                    install: Some((
                        "java -jar neoforge-installer.jar --installServer".into(),
                        installed,
                    )),
                    run: Run::Script("neoforge-".into()),
                })
            }
            Loader::Forge | Loader::NeoForge => {
                let full = match pack.loader {
                    Loader::NeoForge => {
                        format!("{minecraft}-{}", build_number(minecraft, version))
                    }
                    _ => self.forge_full_version(minecraft, version).await?,
                };
                let full = plain(&full)?;
                self.forge_installer(pack.loader, full, to).await?;
                Ok(Start {
                    jar: Some("forge-installer.jar"),
                    install: Some((
                        "java -jar forge-installer.jar --installServer".into(),
                        installed,
                    )),
                    run: Run::Script(format!("forge-{full}")),
                })
            }
            Loader::Vanilla => {
                let details = self.minecraft_details(minecraft).await?;
                let url = details["downloads"]["server"]["url"].as_str();
                let url = url.ok_or_else(|| {
                    Error::msg(format!("Minecraft {minecraft} has no server to download"))
                })?;
                let path = url.strip_prefix("https://").unwrap_or_default();
                for part in path.split('/') {
                    plain(part)?;
                }
                Ok(Start {
                    jar: None,
                    install: Some((format!("curl -fL -o server.jar https://{path}"), installed)),
                    run: Run::Jar("server.jar".into()),
                })
            }
        }
    }

    async fn newest_installer(&self, url: &str) -> Result<Installer> {
        let all: Vec<Installer> = self.get(url.to_owned(), &[]).await?;
        let mut all = all.into_iter();
        let none = || Error::msg("The mod loader has no server to download");
        let first = all.next().ok_or_else(none)?;
        if first.stable {
            return Ok(first);
        }
        Ok(all.find(|i| i.stable).unwrap_or(first))
    }
}

#[derive(Deserialize)]
struct Installer {
    url: String,
    version: String,
    /// Quilt doesn't say.
    #[serde(default)]
    stable: bool,
}

/// Refuses anything that could be more than a name or number in a script. Versions
/// come from pack files, and those come from anyone.
fn plain(text: &str) -> Result<&str> {
    let legal = |c: char| c.is_ascii_alphanumeric() || "._+-".contains(c);
    if !text.is_empty() && !text.starts_with('-') && text.chars().all(legal) {
        return Ok(text);
    }
    Err(Error::msg(format!(
        "Packyard can't make a server for version {text:?}"
    )))
}

impl Start {
    fn bat(&self, java: &Java) -> String {
        let install = self.install.as_ref().map_or(String::new(), |(run, made)| {
            let there = |go: &str| -> String {
                let checks = made.iter().map(|f| format!("if not exist {f} goto {go}\n"));
                checks.collect()
            };
            let marker = marker(made);
            let mark = marker.map_or(String::new(), |f| {
                format!("if errorlevel 1 goto failed\n>{f} echo Delete this to install the server again.\n")
            });
            format!(
                "{}goto run\n:download\n\
                 echo Downloading the server. This takes a few minutes, and only happens once.\n\
                 {run}\n{mark}{}",
                there("download"),
                there("failed")
            )
        });
        let run = match &self.run {
            Run::Jar(jar) => format!("java -Xmx%MEMORY% -jar {jar} nogui"),
            // Its script ends with a pause of its own.
            Run::Script(jar) => format!(
                "set \"JDK_JAVA_OPTIONS=-Xmx%MEMORY%\"\n\
                 if exist run.bat call run.bat nogui\n\
                 if exist run.bat exit /b\n\
                 for %%f in ({jar}*.jar) do set \"JAR=%%f\"\n\
                 java -Xmx%MEMORY% -jar \"%JAR%\" nogui"
            ),
        };
        fill(START_BAT, java, ["NEQ", "LSS"], &install, &run).replace('\n', "\r\n")
    }

    fn sh(&self, java: &Java) -> String {
        let install = self.install.as_ref().map_or(String::new(), |(run, made)| {
            let there: Vec<String> = made.iter().map(|f| format!("[ -e {f} ]")).collect();
            let there = there.join(" && ");
            let mark = marker(made).map_or(String::new(), |f| {
                format!(" || failed\n  echo \"Delete this to install the server again.\" > {f}")
            });
            format!(
                "if ! {{ {there}; }}; then\n  \
                 echo \"Downloading the server. This takes a few minutes, and only happens once.\"\n  \
                 {run}{mark}\n  {{ {there}; }} || failed\nfi"
            )
        });
        let run = match &self.run {
            Run::Jar(jar) => format!("exec java \"-Xmx$MEMORY\" -jar {jar} nogui"),
            Run::Script(jar) => format!(
                "if [ -e run.sh ]; then\n  export JDK_JAVA_OPTIONS=\"-Xmx$MEMORY\"\n  \
                 exec sh run.sh nogui\nfi\n\
                 for jar in {jar}*.jar; do :; done\n\
                 exec java \"-Xmx$MEMORY\" -jar \"$jar\" nogui"
            ),
        };
        fill(START_SH, java, ["-ne", "-lt"], &install, &run)
    }
}

/// The file the script itself writes after an install, for installers that report
/// whether they worked.
fn marker(made: &[&'static str]) -> Option<&'static str> {
    made.iter().copied().find(|f| f.ends_with(".txt"))
}

/// Mods for Java 8 don't start on anything newer. Later versions are less strict.
fn fill(script: &str, java: &Java, [other, older]: [&str; 2], install: &str, run: &str) -> String {
    let wrong = if java.version == 8 { other } else { older };
    script
        .replace("\r\n", "\n")
        .replace("{component}", &java.component)
        .replace("{java}", &java.version.to_string())
        .replace("{wrong}", wrong)
        .replace("{install}\n", &with_break(install))
        .replace("{run}\n", &with_break(run))
}

fn with_break(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    format!("{}\n", text.trim_end())
}

fn add_start(zip: &mut ZipWriter<File>, start: &Start, java: &Java, jar: &Path) -> Result<()> {
    let options = SimpleFileOptions::default();
    let how_to = HOW_TO.replace("\r\n", "\n").replace('\n', "\r\n");
    zip.start_file("How to start.txt", options)?;
    zip.write_all(how_to.as_bytes())?;
    zip.start_file("start.bat", options)?;
    zip.write_all(start.bat(java).as_bytes())?;
    zip.start_file("start.sh", options.unix_permissions(0o755))?;
    zip.write_all(start.sh(java).as_bytes())?;
    if let Some(name) = start.jar {
        zip.start_file(name, options)?;
        io::copy(&mut File::open(jar)?, zip)?;
    }
    Ok(())
}

/// Returns how many files went in.
fn add_files(
    zip: &mut ZipWriter<File>,
    game: &Path,
    extras: &[String],
    leave: &HashSet<String>,
) -> Result<usize> {
    let options = SimpleFileOptions::default();
    let mut added = 0;
    let shared = SHARED_FOLDERS
        .into_iter()
        .filter(|f| !PLAYER_FOLDERS.contains(f));
    let extras = extras
        .iter()
        .map(String::as_str)
        .filter(|name| !PLAYER_EXTRAS.contains(&name.to_lowercase().as_str()));
    for top in shared.chain(extras).map(|f| game.join(f)) {
        if !top.exists() {
            continue;
        }
        for entry in WalkDir::new(top).sort_by_file_name() {
            let entry = entry.map_err(io::Error::from)?;
            let Ok(relative) = entry.path().strip_prefix(game) else {
                continue;
            };
            let name = relative.to_string_lossy().replace('\\', "/");
            let lower = name.to_lowercase();
            let off = lower.ends_with(".disabled");
            // The game keeps session.lock locked while a world is open.
            let lock = entry.file_name() == "session.lock";
            if !entry.file_type().is_file() || off || lock || leave.contains(&lower) {
                continue;
            }
            zip.start_file(name, options)?;
            io::copy(&mut File::open(entry.path())?, zip)?;
            added += 1;
        }
    }
    Ok(added)
}
