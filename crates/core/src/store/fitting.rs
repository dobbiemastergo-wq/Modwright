//! Makes what is added to a pack work together with the rest of it, going by what
//! the mod files themselves say. If a mod needs another version of a mod that is
//! already there, that one is changed too.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
    sync::Arc,
};

use super::{
    backups::Change,
    download_all,
    switching::switched,
    updates::{installed, is_mod, mods_in, why_not},
};
use crate::{
    Api, Error, Kind, Pack, PackFile, Result, Version,
    jar::{self, Mod},
    paths::{safe_file_name, safe_relative},
    resolve::required,
    rules::{Installed, LOADER_KEY, Problem, ProblemId, Setup},
    versions::is_newer,
};

/// At the start of what `make_fit` says when there is no way to make it work.
pub(super) const WOULDNT_START: &str = "Nothing was added, because the pack wouldn't start. ";

/// What has to change in a pack, besides what is added.
#[derive(Default)]
pub(super) struct Fit {
    /// Other versions of files in the pack, by their place in it.
    pub replaced: BTreeMap<usize, PackFile>,
    pub loader_version: Option<String>,
    /// What the mods need and what isn't there.
    missing: Vec<Problem>,
    /// Paths of new files that don't say what they need.
    silent: HashSet<String>,
}

impl Fit {
    /// Whether this project really needs something that can't be found.
    pub fn is_missed(&self, files: &[PackFile], project: &str) -> bool {
        let mut own = files
            .iter()
            .filter(|f| f.project_id.as_deref() == Some(project));
        own.any(|f| {
            self.silent.contains(&f.path)
                || self.missing.iter().any(|p| p.involved.contains(&f.path))
        })
    }

    pub fn changes(&self, pack: &Pack) -> Vec<Change> {
        let files = self.replaced.iter().map(|(i, new)| Change {
            path: Some(new.path.clone()),
            title: new.title.clone(),
            from: Some(pack.files[*i].version_number.clone().unwrap_or_default()),
            to: new.version_number.clone().unwrap_or_default(),
        });
        let loader = self.loader_version.iter().map(|new| Change {
            path: None,
            title: pack.loader.name().into(),
            from: Some(pack.loader_version.clone()),
            to: new.clone(),
        });
        files.chain(loader).collect()
    }

    pub fn notes(&self, pack: &Pack) -> Vec<String> {
        let changes = self.changes(pack);
        let mut notes: Vec<String> = changes
            .iter()
            .map(|c| {
                let from = c.from.as_deref().unwrap_or_default();
                format!(
                    "{} was changed from {from} to {}, so that they work together.",
                    c.title, c.to
                )
            })
            .collect();
        if !changes.is_empty() {
            notes.push("The pack was backed up first.".into());
        }
        notes.extend(self.missing());
        notes
    }

    /// What the mods need and what isn't there.
    pub fn missing(&self) -> impl Iterator<Item = String> {
        self.missing.iter().map(|p| p.text.clone())
    }
}

/// Another version of something that could solve a problem.
enum Other {
    /// Of a file that is being added, by its place in that list.
    New(usize, PackFile),
    /// Of a file in the pack.
    Old(usize, PackFile),
    Loader(String),
}

/// One way to do it.
#[derive(Clone)]
struct Attempt {
    files: Vec<PackFile>,
    replaced: BTreeMap<usize, PackFile>,
    loader_version: Option<String>,
}

struct Fitting<'a> {
    api: &'a Api,
    pack: &'a Pack,
    game: &'a Path,
    temp: &'a Path,
    /// The project that must keep its version.
    fixed: Option<&'a str>,
    /// The mods folder, with what will be switched on.
    now: Vec<Installed>,
    /// Trouble the pack already has.
    known: HashSet<ProblemId>,
    /// What downloaded files say, by their hash.
    rules: HashMap<String, Option<Arc<Vec<Mod>>>>,
}

/// Looks for versions that work together, and downloads those to `temp`. The new
/// `files` must be there already. Fails if there is no way to make it work.
pub(super) async fn make_fit(
    api: &Api,
    pack: &Pack,
    game: &Path,
    files: &mut Vec<PackFile>,
    switch_on: &[usize],
    fixed: Option<&str>,
    temp: &Path,
) -> Result<Fit> {
    let mut now = mods_in(pack, game)?;
    let known = problems(pack, &pack.loader_version, now.clone());
    for file in switch_on.iter().map(|i| &pack.files[*i]) {
        let path = switched(&file.path, true);
        let place = game.join(safe_relative(&file.path)?);
        if path.starts_with(Kind::Mod.folder()) && place.is_file() {
            let mods = jar::read(&place, pack.loader).ok().map(Arc::new);
            now.push(installed(&path, file, mods));
        }
    }
    let mut fitting = Fitting {
        api,
        pack,
        game,
        temp,
        fixed,
        now,
        known: known.into_iter().map(|p| p.id).collect(),
        rules: HashMap::new(),
    };
    let mut best = Attempt {
        files: files.clone(),
        replaced: BTreeMap::new(),
        loader_version: None,
    };
    let mut left = fitting.problems(&best)?;
    while let Some(clash) = left.iter().find(|p| !p.is_missing()) {
        let Some(better) = fitting.improve(&best, &left).await? else {
            return Err(Error::msg(format!("{WOULDNT_START}{}", clash.text)));
        };
        (best, left) = better;
    }
    *files = best.files;
    let silent = files.iter().filter(|f| {
        let rules = fitting.rules.get(&f.sha512).and_then(|r| r.as_ref());
        rules.is_none_or(|mods| mods.is_empty())
    });
    Ok(Fit {
        silent: silent.map(|f| f.path.clone()).collect(),
        replaced: best.replaced,
        loader_version: best.loader_version,
        missing: left,
    })
}

fn problems(pack: &Pack, loader_version: &str, installed: Vec<Installed>) -> Vec<Problem> {
    let setup = Setup {
        minecraft: &pack.minecraft,
        loader: pack.loader,
        loader_version,
        installed,
    };
    let mut problems = setup.problems();
    problems.retain(|p| p.fatal);
    problems
}

impl Fitting<'_> {
    /// What would keep the game from starting, apart from what already does.
    fn problems(&mut self, attempt: &Attempt) -> Result<Vec<Problem>> {
        for file in attempt.files.iter().chain(attempt.replaced.values()) {
            if is_mod(file) && !self.rules.contains_key(&file.sha512) {
                let path = self.temp.join(safe_relative(&file.path)?);
                let mods = jar::read(&path, self.pack.loader).ok().map(Arc::new);
                self.rules.insert(file.sha512.clone(), mods);
            }
        }
        let with_rules = |key: &str, file: &PackFile| {
            installed(key, file, self.rules.get(&file.sha512).cloned().flatten())
        };
        let mut all = self.now.clone();
        for (i, file) in &attempt.replaced {
            let key = &self.pack.files[*i].path;
            for old in all.iter_mut().filter(|o| o.key == *key) {
                *old = with_rules(key, file);
            }
        }
        let new = attempt.files.iter().filter(|f| is_mod(f));
        all.extend(new.map(|f| with_rules(&f.path, f)));
        let loader_version = attempt.loader_version.as_ref();
        let loader_version = loader_version.unwrap_or(&self.pack.loader_version);
        let mut problems = problems(self.pack, loader_version, all);
        problems.retain(|p| !self.known.contains(&p.id));
        Ok(problems)
    }

    /// Changes one thing so that fewer problems are left, if that is possible.
    async fn improve(
        &mut self,
        attempt: &Attempt,
        left: &[Problem],
    ) -> Result<Option<(Attempt, Vec<Problem>)>> {
        let mut tried = HashSet::new();
        for problem in left {
            for key in &problem.involved {
                if !tried.insert(key) {
                    continue;
                }
                for other in self.others(attempt, key).await? {
                    let mut next = attempt.clone();
                    let file = match other {
                        Other::New(i, file) => {
                            next.files[i] = file.clone();
                            Some(file)
                        }
                        Other::Old(i, file) => {
                            next.replaced.insert(i, file.clone());
                            Some(file)
                        }
                        Other::Loader(version) => {
                            next.loader_version = Some(version);
                            None
                        }
                    };
                    if let Some(file) = file {
                        download_all(self.api, &[file], self.temp, &|_, _| {}).await?;
                    }
                    let then = self.problems(&next)?;
                    if then.len() < left.len() {
                        return Ok(Some((next, then)));
                    }
                }
            }
        }
        Ok(None)
    }

    /// Other versions of the file with this key that may be used instead.
    async fn others(&self, attempt: &Attempt, key: &str) -> Result<Vec<Other>> {
        if key == LOADER_KEY {
            let pack = self.pack;
            let newest = match self.api.loader_version(pack.loader, &pack.minecraft).await {
                Err(Error::Message(_)) => None,
                found => Some(found?),
            };
            let now = attempt.loader_version.as_ref();
            let now = now.unwrap_or(&pack.loader_version);
            let newest = newest.filter(|v| is_newer(v, now));
            return Ok(newest.map(Other::Loader).into_iter().collect());
        }
        if let Some(i) = attempt.files.iter().position(|f| f.path == key) {
            let versions = self.versions(attempt, &attempt.files[i]).await?;
            return Ok(versions.into_iter().map(|f| Other::New(i, f)).collect());
        }
        let Some(i) = self.pack.files.iter().position(|f| f.path == key) else {
            return Ok(Vec::new());
        };
        let file = &self.pack.files[i];
        if file.pinned || why_not(file, self.game)?.is_some() {
            return Ok(Vec::new());
        }
        let file = attempt.replaced.get(&i).unwrap_or(file);
        let versions = self.versions(attempt, file).await?;
        Ok(versions.into_iter().map(|f| Other::Old(i, f)).collect())
    }

    /// The exact versions that other files ask for, and then the best one.
    async fn versions(&self, attempt: &Attempt, file: &PackFile) -> Result<Vec<PackFile>> {
        let Some(project) = &file.project_id else {
            return Ok(Vec::new());
        };
        if self.fixed == Some(project.as_str()) || !is_mod(file) {
            return Ok(Vec::new());
        }
        let old = self.pack.files.iter().enumerate();
        let old = old.filter(|(i, f)| f.is_on() && !attempt.replaced.contains_key(i));
        let all = attempt.files.iter().chain(attempt.replaced.values());
        let mut ids: Vec<&String> = Vec::new();
        for other in all.chain(old.map(|(_, f)| f)) {
            let asks = required(&other.dependencies);
            let asks = asks.filter(|d| d.project_id.as_ref() == Some(project));
            for id in asks.filter_map(|d| d.version_id.as_ref()) {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        let tags = Kind::Mod.accepted_tags(self.pack.loader);
        let mut found: Vec<Version> = Vec::new();
        for id in ids {
            match self.api.version(id).await {
                Err(error) if error.is_not_found() => {}
                version => found.push(version?),
            }
        }
        let best = self
            .api
            .best_version(project, &self.pack.minecraft, tags)
            .await?;
        found.extend(best);
        let mut seen = HashSet::from([file.version_id.clone().unwrap_or_default()]);
        let mut files = Vec::new();
        for version in found {
            let fits = version.fits(&self.pack.minecraft, tags);
            if fits
                && seen.insert(version.id.clone())
                && let Some(new) = version.main_file()
            {
                files.push(PackFile {
                    path: format!("{}/{}", Kind::Mod.folder(), safe_file_name(&new.filename)?),
                    version_number: Some(version.version_number.clone()),
                    version_id: Some(version.id.clone()),
                    url: new.url.clone(),
                    sha1: new.hashes.sha1.clone(),
                    sha512: new.hashes.sha512.clone(),
                    size: new.size,
                    dependencies: version.dependencies.clone(),
                    ..file.clone()
                });
            }
        }
        Ok(files)
    }
}
