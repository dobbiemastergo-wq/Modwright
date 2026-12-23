//! Decides which mods and other content a pack gets when the whole pack is
//! updated or matched with a friend's. It only decides: nothing is changed here.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

use serde::{Deserialize, Serialize};

use super::{
    Unchecked,
    switching::switched,
    updates::{installed, is_mod},
};
use crate::{
    Kind, Loader, PackFile,
    jar::Mod,
    rules::{Installed, LOADER_KEY, Problem, Setup},
    versions::is_newer,
};

/// A file, with what is needed to compare it.
#[derive(Debug, Clone)]
pub struct Item {
    pub file: PackFile,
    /// Where it is on this PC.
    pub at: PathBuf,
    /// When this version came out, if Modrinth has it.
    pub date: Option<String>,
    /// What a mod says about itself. Nothing if it can't be read.
    pub mods: Option<Arc<Vec<Mod>>>,
}

/// A file the pack had when it was installed or last updated.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Before {
    pub path: String,
    pub sha512: String,
    pub project_id: Option<String>,
}

pub struct Target<'a> {
    pub minecraft: &'a str,
    pub loader: Loader,
    pub loader_version: &'a str,
}

impl Target<'_> {
    /// Whether mods for one also work on the other.
    pub fn is_like(&self, other: &Target) -> bool {
        self.minecraft == other.minecraft && self.loader == other.loader
    }
}

pub struct Merge<'a> {
    pub now: Target<'a>,
    pub next: Target<'a>,
    pub ours: &'a [Item],
    pub theirs: &'a [Item],
    pub before: &'a [Before],
    /// Versions of the player's own mods for another Minecraft or loader, by the
    /// path of the current file. Nothing if there is no such version.
    pub adapted: &'a HashMap<String, Option<Item>>,
    /// The other side is a code, which can't hold files that aren't on Modrinth.
    pub is_code: bool,
    /// Versions the code has but Modrinth doesn't any more.
    pub gone: &'a HashSet<String>,
    /// Make the mods the same as a friend's, instead of updating the pack.
    pub matching: bool,
    /// When matching, keep the mods that only the player has.
    pub keep_extra: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeKind {
    Added,
    Updated,
    Removed,
    SwitchedOn,
    SwitchedOff,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackChange {
    pub kind: ChangeKind,
    pub title: String,
    pub icon_url: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    /// Where the file is afterwards, unless it is removed.
    #[serde(skip)]
    pub path: Option<String>,
}

#[derive(Debug, Default)]
pub struct Merged {
    /// The files afterwards, and where to get each.
    pub files: Vec<(PackFile, PathBuf)>,
    pub loader_version: String,
    pub changes: Vec<PackChange>,
    /// Mods the player added, which stay.
    pub yours: Vec<String>,
    /// What the player removed earlier, which stays away.
    pub stays_out: Vec<String>,
    /// What the player added that doesn't work with the rest.
    pub left_out: Vec<Unchecked>,
    /// Mods that a code says nothing about.
    pub unknown: Vec<String>,
    pub warnings: Vec<String>,
}

/// What happens with a file of the other side.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Pick {
    Theirs {
        on: bool,
    },
    /// The player already has a newer version.
    Mine,
    /// The player removed it.
    Out,
}

/// What happens with a file only the player has.
#[derive(Debug, Clone, PartialEq)]
enum Extra {
    Stay,
    /// The other side doesn't have it any more.
    Dropped,
    Leave(String),
}

pub fn bare(path: &str) -> String {
    switched(path, true).to_lowercase()
}

fn own_id(item: &Item) -> Option<&str> {
    let mods = item.mods.as_ref()?;
    mods.iter().find(|m| !m.nested).map(|m| m.id.as_str())
}

fn same_project(a: Option<&String>, b: Option<&String>) -> bool {
    a.is_some() && a == b
}

type Test<'a> = &'a dyn Fn(&Item, &Item) -> bool;

/// For each of their files the player's version of it, if there is one.
fn pair(theirs: &[Item], ours: &[Item]) -> Vec<Option<usize>> {
    let folder = |i: &Item| i.file.path.split('/').next().map(str::to_owned);
    let tests: [Test; 4] = [
        &|a, b| a.file.sha512 == b.file.sha512,
        &|a, b| same_project(a.file.project_id.as_ref(), b.file.project_id.as_ref()),
        &|a, b| own_id(a).is_some() && own_id(a) == own_id(b),
        &|a, b| bare(&a.file.path) == bare(&b.file.path),
    ];
    let mut pairs = vec![None; theirs.len()];
    let mut taken = HashSet::new();
    for test in tests {
        for (t, pair) in theirs.iter().zip(&mut pairs) {
            if pair.is_none() {
                let fits = |(i, o): &(usize, &Item)| {
                    !taken.contains(i) && folder(t) == folder(o) && test(t, o)
                };
                *pair = ours.iter().enumerate().find(fits).map(|(i, _)| i);
                taken.extend(*pair);
            }
        }
    }
    pairs
}

struct State<'a> {
    m: &'a Merge<'a>,
    pairs: Vec<Option<usize>>,
    picks: Vec<Pick>,
    extras: Vec<(usize, Extra)>,
    own_loader: bool,
}

impl Merge<'_> {
    /// Files that only the player has and that the pack never had.
    pub fn added_by_player(&self) -> Vec<&Item> {
        let pairs = pair(self.theirs, self.ours);
        let alone = |(i, _): &(usize, &Item)| !pairs.contains(&Some(*i));
        let ours = self.ours.iter().enumerate().filter(alone);
        ours.map(|(_, o)| o)
            .filter(|o| !self.was_there(o))
            .collect()
    }

    fn was_there(&self, item: &Item) -> bool {
        self.before.iter().any(|b| {
            b.sha512 == item.file.sha512
                || bare(&b.path) == bare(&item.file.path)
                || same_project(b.project_id.as_ref(), item.file.project_id.as_ref())
        })
    }

    /// Whether the code would say so if the friend didn't have it.
    fn is_comparable(&self, item: &Item) -> bool {
        let version = item.file.version_id.as_ref();
        !self.is_code || version.is_some_and(|v| !self.gone.contains(v))
    }

    pub fn run(&self) -> Merged {
        let mut state = self.start();
        state.settle();
        state.finish()
    }

    fn start(&self) -> State<'_> {
        let like = self.now.is_like(&self.next);
        let pairs = pair(self.theirs, self.ours);
        let picks = self.theirs.iter().zip(&pairs).map(|(t, o)| {
            let Some(o) = o.map(|i| &self.ours[i]) else {
                return if self.matching || !self.was_there(t) {
                    Pick::Theirs { on: t.file.is_on() }
                } else {
                    Pick::Out
                };
            };
            if self.matching {
                return Pick::Theirs { on: t.file.is_on() };
            }
            // Going by the date only makes sense for a version the player chose.
            let chosen = !self.before.iter().any(|b| b.sha512 == o.file.sha512);
            if like && chosen && o.date.is_some() && t.date.is_some() && o.date > t.date {
                Pick::Mine
            } else {
                Pick::Theirs { on: o.file.is_on() }
            }
        });
        let picks = picks.collect();
        let alone = (0..self.ours.len()).filter(|i| !pairs.contains(&Some(*i)));
        let extras = alone.map(|i| {
            let o = &self.ours[i];
            let drops = if self.matching {
                !self.keep_extra && o.file.is_active_mod()
            } else {
                self.was_there(o)
            };
            let state = if drops && self.is_comparable(o) {
                Extra::Dropped
            } else if let Some(None) = self.adapted.get(&o.file.path) {
                let (loader, minecraft) = (self.next.loader.name(), self.next.minecraft);
                Extra::Leave(format!("It has no version for {loader} {minecraft}"))
            } else {
                Extra::Stay
            };
            (i, state)
        });
        let extras = extras.collect();
        let newer = is_newer(self.now.loader_version, self.next.loader_version);
        State {
            m: self,
            pairs,
            picks,
            extras,
            own_loader: !self.matching && like && newer,
        }
    }

    /// The version of the player's own file that fits the pack afterwards.
    fn adapt<'b>(&'b self, item: &'b Item) -> &'b Item {
        let other = self.adapted.get(&item.file.path);
        other.and_then(|o| o.as_ref()).unwrap_or(item)
    }
}

fn rules(key: String, item: &Item) -> Installed {
    installed(&key, &item.file, item.mods.clone())
}

impl State<'_> {
    fn loader_version(&self) -> &str {
        if self.own_loader {
            self.m.now.loader_version
        } else {
            self.m.next.loader_version
        }
    }

    /// Problems this would have that neither side has by itself. What the pack's
    /// own author lives with isn't a reason to refuse.
    fn problems(&self) -> Vec<Problem> {
        let m = self.m;
        let of = |target: &Target, loader_version: &str, installed: Vec<Installed>| {
            let setup = Setup {
                minecraft: target.minecraft,
                loader: target.loader,
                loader_version,
                installed,
            };
            setup.problems()
        };
        let theirs = m.theirs.iter().enumerate();
        let theirs = theirs.filter(|(_, t)| t.file.is_active_mod());
        let theirs = theirs.map(|(i, t)| rules(format!("t{i}"), t)).collect();
        let mut known: HashSet<_> = of(&m.next, m.next.loader_version, theirs)
            .into_iter()
            .map(|p| p.id)
            .collect();
        if m.now.is_like(&m.next) {
            let ours = m.ours.iter().enumerate();
            let ours = ours.filter(|(_, o)| o.file.is_active_mod());
            let ours = ours.map(|(i, o)| {
                let place = self.pairs.iter().position(|p| *p == Some(i));
                rules(place.map_or(format!("o{i}"), |t| format!("t{t}")), o)
            });
            let now = of(&m.now, m.now.loader_version, ours.collect());
            known.extend(now.into_iter().map(|p| p.id));
        }

        let mut all = Vec::new();
        for (i, pick) in self.picks.iter().enumerate() {
            let item = match pick {
                Pick::Theirs { on: true } => &m.theirs[i],
                Pick::Mine => &m.ours[self.pairs[i].unwrap_or_default()],
                _ => continue,
            };
            // A file that is switched on here can be one that is off on their side.
            if is_mod(&item.file) && (*pick != Pick::Mine || item.file.is_on()) {
                all.push(rules(format!("t{i}"), item));
            }
        }
        for (i, extra) in &self.extras {
            if *extra == Extra::Stay && m.ours[*i].file.is_active_mod() {
                all.push(rules(format!("o{i}"), m.adapt(&m.ours[*i])));
            }
        }
        let mut problems = of(&m.next, self.loader_version(), all);
        problems.retain(|p| !known.contains(&p.id));
        problems
    }

    /// Gives up the player's own choices one by one until the pack would start.
    /// Every step gives up at least one, so this ends.
    fn settle(&mut self) {
        while let Some(problem) = self.problems().into_iter().find(|p| p.fatal) {
            if !self.give_up(Some(&problem)) && !self.give_up(None) {
                break;
            }
        }
    }

    /// Gives up what has to do with the problem, or the next best thing without
    /// one. Says whether there was anything to give up.
    fn give_up(&mut self, problem: Option<&Problem>) -> bool {
        let m = self.m;
        let has = |key: String| problem.is_none_or(|p| p.involved.contains(&key));
        let answers = |item: &Item| {
            let mods = item.mods.iter().flat_map(|m| m.iter());
            problem.is_none_or(|p| mods.clone().any(|m| m.answers_to(&p.id.target)))
        };
        for (i, pick) in self.picks.iter_mut().enumerate() {
            let on = m.theirs[i].file.is_on();
            let change = match pick {
                Pick::Mine => has(format!("t{i}")) || answers(&m.theirs[i]),
                Pick::Out | Pick::Theirs { on: false } => {
                    on && is_mod(&m.theirs[i].file) && answers(&m.theirs[i])
                }
                Pick::Theirs { on: true } => false,
            };
            if change {
                *pick = Pick::Theirs { on };
                return true;
            }
        }
        if self.own_loader && has(LOADER_KEY.into()) {
            self.own_loader = false;
            return true;
        }
        for (i, extra) in &mut self.extras {
            let back = *extra == Extra::Dropped && !m.matching;
            if let (true, Some(_)) = (back && answers(&m.ours[*i]), problem) {
                // One of the player's own mods still needs it.
                *extra = Extra::Stay;
                return true;
            }
        }
        for (i, extra) in &mut self.extras {
            if *extra == Extra::Stay && m.ours[*i].file.is_active_mod() && has(format!("o{i}")) {
                let reason = problem.map(|p| p.text.clone());
                *extra = Extra::Leave(reason.unwrap_or("It clashes with the rest".into()));
                return true;
            }
        }
        false
    }

    fn finish(self) -> Merged {
        let m = self.m;
        let mut out = Merged {
            loader_version: self.loader_version().to_owned(),
            warnings: self.problems().into_iter().map(|p| p.text).collect(),
            ..Merged::default()
        };
        let mut names = HashSet::new();
        for (i, pick) in self.picks.iter().enumerate() {
            let theirs = &m.theirs[i];
            let mine = self.pairs[i].map(|o| &m.ours[o]);
            let on = match (pick, mine) {
                (Pick::Out, _) => {
                    out.stays_out.push(theirs.file.title.clone());
                    continue;
                }
                (Pick::Mine, Some(mine)) => {
                    names.insert(bare(&mine.file.path));
                    out.files.push((mine.file.clone(), mine.at.clone()));
                    continue;
                }
                (Pick::Theirs { on }, _) => *on,
                (Pick::Mine, None) => theirs.file.is_on(),
            };
            // The game remembers resource packs and shaders by their file name.
            let keeps_name = |o: &&Item| !is_mod(&o.file) && Kind::of(&o.file).is_some();
            let same = mine.filter(|o| o.file.sha512 == theirs.file.sha512);
            let path = mine.filter(keeps_name).or(same).unwrap_or(theirs);
            let mut file = theirs.file.clone();
            file.path = switched(&path.file.path, on);
            names.insert(bare(&file.path));
            let kind = match mine {
                None => Some(ChangeKind::Added),
                Some(_) if same.is_none() => Some(ChangeKind::Updated),
                Some(o) if o.file.is_on() == on => None,
                Some(_) if on => Some(ChangeKind::SwitchedOn),
                Some(_) => Some(ChangeKind::SwitchedOff),
            };
            if let Some(kind) = kind {
                out.changes.push(PackChange {
                    kind,
                    title: file.title.clone(),
                    icon_url: file.icon_url.clone(),
                    from: mine.and_then(|o| o.file.version_number.clone()),
                    to: file.version_number.clone(),
                    path: Some(file.path.clone()),
                });
            }
            out.files.push((file, theirs.at.clone()));
        }
        for (i, extra) in self.extras {
            let old = &m.ours[i];
            let change = |kind, to: Option<&Item>| PackChange {
                kind,
                title: old.file.title.clone(),
                icon_url: old.file.icon_url.clone(),
                from: old.file.version_number.clone(),
                to: to.and_then(|n| n.file.version_number.clone()),
                path: to.map(|n| n.file.path.clone()),
            };
            match extra {
                Extra::Dropped => out.changes.push(change(ChangeKind::Removed, None)),
                Extra::Leave(reason) => out.left_out.push(Unchecked {
                    title: old.file.title.clone(),
                    reason,
                }),
                Extra::Stay => {
                    let new = m.adapt(old);
                    if !names.insert(bare(&new.file.path)) {
                        out.left_out.push(Unchecked {
                            title: old.file.title.clone(),
                            reason: "The pack has another file with the same name".into(),
                        });
                        continue;
                    }
                    if new.file.sha512 != old.file.sha512 {
                        out.changes.push(change(ChangeKind::Updated, Some(new)));
                    }
                    if m.matching && is_mod(&old.file) && !m.is_comparable(old) {
                        out.unknown.push(old.file.title.clone());
                    } else if !old.file.automatic {
                        out.yours.push(old.file.title.clone());
                    }
                    out.files.push((new.file.clone(), new.at.clone()));
                }
            }
        }
        out.changes.sort_by_key(|c| c.title.to_lowercase());
        out
    }
}
