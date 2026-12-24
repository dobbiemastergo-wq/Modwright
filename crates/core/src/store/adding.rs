//! Adding mods, resource packs and shaders from Modrinth to a pack.

use std::{collections::HashMap, fs, path::Path};

use serde::Serialize;

use super::{
    Store,
    backups::{Change, clean_up, create, discard_snapshot},
    download_all,
    fitting::{Fit, make_fit},
    read_pack,
    switching::{Moves, needed_but_off, switched},
    write_pack,
};
use crate::{
    Api, Error, Kind, Loader, Pack, PackFile, Progress, Result,
    halt::WorkFolder,
    jar,
    paths::safe_relative,
    resolve::{self, Wanted},
};

/// Mods that make shaders work, by their id on Modrinth and in the game. Iris
/// comes first because it is the original. Oculus is its version for Forge.
pub(crate) const SHADER_MODS: [(&str, &str); 2] = [("YL57xq9U", "iris"), ("GchcoXML", "oculus")];

#[derive(Debug, Serialize)]
pub struct AddOutcome {
    pub pack: Pack,
    /// Titles of everything else that was added.
    pub also_added: Vec<String>,
    pub notes: Vec<String>,
}

/// Downloaded files that aren't in the pack yet. They are deleted with this.
pub struct Adding {
    pub(super) project: String,
    /// The pack that this was worked out for.
    pub(super) before: Pack,
    files: Vec<PackFile>,
    /// Places in the pack of files that have to be switched on.
    switch_on: Vec<usize>,
    /// What has to change in the pack so that everything works together.
    fit: Fit,
    notes: Vec<String>,
    temp: WorkFolder,
}

/// Whether a pack has a mod that makes shaders work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ShaderMod {
    Ready,
    /// It is in the pack, but switched off.
    Off {
        title: String,
        path: String,
    },
    /// This one can be added.
    Missing {
        title: String,
        project: String,
    },
    /// There is none for this mod loader and Minecraft version.
    Unavailable,
}

impl Store {
    /// Adds a project from Modrinth and everything it needs. Either all of it is
    /// added or nothing. `with_shader_mod` also makes sure that shaders work.
    pub async fn add(
        &self,
        api: &Api,
        id: &str,
        kind: Kind,
        project: &str,
        with_shader_mod: bool,
        progress: Progress<'_>,
    ) -> Result<AddOutcome> {
        let wanted = Wanted::new(kind, project);
        self.add_version(api, id, wanted, with_shader_mod, progress)
            .await
    }

    /// Like `add`, but `wanted` can also say which version it has to be.
    pub async fn add_version(
        &self,
        api: &Api,
        id: &str,
        wanted: Wanted,
        with_shader_mod: bool,
        progress: Progress<'_>,
    ) -> Result<AddOutcome> {
        let adding = self
            .prepare_add(api, id, wanted, with_shader_mod, None, progress)
            .await?;
        self.finish_add(&adding)?
            .ok_or_else(|| Error::msg("The pack was changed in the meantime. Try again."))
    }

    /// Downloads what has to be added, beside the pack. The pack may change while
    /// this runs. `earlier` is an attempt that didn't fit the pack anymore, whose
    /// files don't have to be downloaded again.
    pub async fn prepare_add(
        &self,
        api: &Api,
        id: &str,
        wanted: Wanted,
        with_shader_mod: bool,
        earlier: Option<Adding>,
        progress: Progress<'_>,
    ) -> Result<Adding> {
        let kind = wanted.kind.unwrap_or(Kind::Mod);
        let project = wanted.project.clone().unwrap_or_default();
        let version = wanted.version.clone();
        let folder = self.ready(id)?;
        let pack = read_pack(&folder)?;
        if resolve::installed(&pack, &project) {
            return Err(Error::msg(format!(
                "This {} is already in the pack",
                kind.name()
            )));
        }
        let mut wanted = vec![wanted];
        let mut switch_on = Vec::new();
        if with_shader_mod {
            match self.shader_mod(api, id).await? {
                ShaderMod::Missing { project, .. } => {
                    wanted.push(Wanted::new(Kind::Mod, &project));
                }
                ShaderMod::Off { path, .. } => {
                    switch_on.extend(pack.files.iter().position(|f| f.path == path));
                }
                ShaderMod::Ready | ShaderMod::Unavailable => {}
            }
        }
        let plan = resolve::plan_add(api, &pack, wanted).await?;
        let is_chosen =
            |f: &PackFile| f.project_id.as_ref() == Some(&project) && f.version_id == version;
        if version.is_some() && !plan.files.iter().any(is_chosen) {
            return Err(Error::msg("That version isn't for this pack"));
        }
        let mut start: Vec<&PackFile> = plan.files.iter().collect();
        start.extend(switch_on.iter().map(|i| &pack.files[*i]));
        for i in needed_but_off(&pack, &start) {
            if !switch_on.contains(&i) {
                switch_on.push(i);
            }
        }

        let game = folder.join("files");
        for file in &plan.files {
            for path in [file.path.clone(), switched(&file.path, false)] {
                if game.join(safe_relative(&path)?).exists() {
                    return Err(Error::msg(format!(
                        "There is already a file called {path} in this pack"
                    )));
                }
            }
        }
        let mut have = HashMap::new();
        if let Some(earlier) = &earlier {
            let replaced = earlier.fit.replaced.values();
            for file in earlier.files.iter().chain(replaced) {
                let path = earlier.temp.path.join(safe_relative(&file.path)?);
                have.insert(file.sha512.to_lowercase(), path);
            }
        }
        let temp = self.temp()?;
        let near = api.with_local(have);
        download_all(&near, &plan.files, &temp.path, progress).await?;
        // The player asked for that very version, so it stays.
        let fixed = version.is_some().then_some(project.as_str());
        let mut files = plan.files;
        let fit = make_fit(
            &near, &pack, &game, &mut files, &switch_on, fixed, &temp.path,
        )
        .await?;
        for absent in plan.absent {
            if fit.is_missed(&files, &absent.by) {
                return Err(Error::Message(absent.why));
            }
        }
        let mut notes = plan.notes;
        notes.extend(fit.notes(&pack));
        Ok(Adding {
            project,
            before: pack,
            files,
            switch_on,
            fit,
            notes,
            temp,
        })
    }

    /// Puts what was downloaded in the pack. Either all of it is added or nothing.
    /// Returns nothing if the pack was changed since, because something else can be
    /// needed now. Then it has to be prepared again.
    pub fn finish_add(&self, adding: &Adding) -> Result<Option<AddOutcome>> {
        // The game may have been started while the download ran.
        let folder = self.ready(&adding.before.id)?;
        let mut pack = read_pack(&folder)?;
        if pack != adding.before {
            return Ok(None);
        }
        let game = folder.join("files");
        let others = adding.files.iter();
        let others = others.filter(|f| f.project_id.as_ref() != Some(&adding.project));
        let also_added = others.map(|f| f.title.clone()).collect();
        let mut notes = adding.notes.clone();
        let changes = adding.fit.changes(&pack);
        let backup = if changes.is_empty() {
            None
        } else {
            let added = adding.files.iter().map(|f| Change {
                path: Some(f.path.clone()),
                title: f.title.clone(),
                from: None,
                to: f.version_number.clone().unwrap_or_default(),
            });
            let title = adding.files.first().map_or("a mod", |f| f.title.as_str());
            let reason = format!("Before adding {title}");
            let changes = changes.into_iter().chain(added).collect();
            Some(create(&folder, &reason, false, changes)?)
        };
        if let Err(error) = put_in(adding, &game, &folder, &mut pack, &mut notes) {
            if let Some(backup) = &backup {
                discard_snapshot(&folder, backup);
            }
            return Err(error);
        }
        if backup.is_some() {
            clean_up(&folder);
        }
        Ok(Some(AddOutcome {
            pack,
            also_added,
            notes,
        }))
    }

    /// Finds out if shaders work in a pack, and what would make them work.
    pub async fn shader_mod(&self, api: &Api, id: &str) -> Result<ShaderMod> {
        let folder = self.folder(id)?;
        let pack = read_pack(&folder)?;
        let found: Vec<&PackFile> = pack.files.iter().filter(|f| is_shader_mod(f)).collect();
        if found.iter().any(|f| f.is_on())
            || has_shader_mod_by_hand(&folder.join("files").join(Kind::Mod.folder()), pack.loader)?
        {
            return Ok(ShaderMod::Ready);
        }
        if let Some(off) = found.first() {
            return Ok(ShaderMod::Off {
                title: off.title.clone(),
                path: off.path.clone(),
            });
        }
        for (project, _) in SHADER_MODS {
            let tags = Kind::Mod.accepted_tags(pack.loader);
            let version = api.best_version(project, &pack.minecraft, tags).await?;
            if version.is_some() {
                let projects = api.projects(&[project.to_owned()]).await?;
                let title = projects.get(project).map(|p| p.title.clone());
                return Ok(ShaderMod::Missing {
                    title: title.unwrap_or_else(|| "a shader mod".into()),
                    project: project.into(),
                });
            }
        }
        Ok(ShaderMod::Unavailable)
    }
}

/// Moves everything to its place. If something goes wrong, it all goes back.
fn put_in(
    adding: &Adding,
    game: &Path,
    folder: &Path,
    pack: &mut Pack,
    notes: &mut Vec<String>,
) -> Result<()> {
    let mut moves = Moves::default();
    let old = adding.temp.path.join("replaced");
    for (i, file) in &adding.fit.replaced {
        let from = safe_relative(&pack.files[*i].path)?;
        moves.make(game.join(&from), old.join(&from))?;
        let path = safe_relative(&file.path)?;
        moves.make(adding.temp.path.join(&path), game.join(&path))?;
        pack.files[*i] = file.clone();
    }
    for file in &adding.files {
        let path = safe_relative(&file.path)?;
        moves.make(adding.temp.path.join(&path), game.join(&path))?;
    }
    for i in &adding.switch_on {
        let file = &mut pack.files[*i];
        let from = game.join(safe_relative(&file.path)?);
        file.path = switched(&file.path, true);
        moves.make(from, game.join(safe_relative(&file.path)?))?;
        notes.push(format!(
            "{} was switched on, because it is needed.",
            file.title
        ));
    }
    if let Some(version) = &adding.fit.loader_version {
        pack.loader_version = version.clone();
    }
    pack.files.extend(adding.files.iter().cloned());
    write_pack(folder, pack)?;
    moves.keep();
    Ok(())
}

pub(super) fn is_shader_mod(file: &PackFile) -> bool {
    let project = file.project_id.as_deref();
    SHADER_MODS.iter().any(|(id, _)| project == Some(id))
}

/// Looks at the files themselves, because players also put mods in the folder.
fn has_shader_mod_by_hand(mods: &Path, loader: Loader) -> Result<bool> {
    if !mods.is_dir() {
        return Ok(false);
    }
    for entry in fs::read_dir(mods)? {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = name.to_lowercase();
        if !name.ends_with(".jar") {
            continue;
        }
        // OptiFine doesn't say what it is in the way that mods do.
        let own = |m: &jar::Mod| !m.nested && SHADER_MODS.iter().any(|(_, id)| m.id == *id);
        let mods = jar::read(&path, loader).unwrap_or_default();
        if name.contains("optifine") || mods.iter().any(own) {
            return Ok(true);
        }
    }
    Ok(false)
}
