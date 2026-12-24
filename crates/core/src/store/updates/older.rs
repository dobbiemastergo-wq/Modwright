//! Finds the newest versions that work when the very newest would break the pack.

use std::{cmp::Reverse, collections::BinaryHeap, collections::VecDeque};

use futures_util::{StreamExt, TryStreamExt, stream};

use super::*;
use crate::{Loader, versions::fabric_compare};

/// How far to go back for one file.
const MOST_VERSIONS: usize = 25;
/// How many versions of a file to download together.
const AT_ONCE: usize = 3;
/// How many combinations to try for one file.
const MOST_TRIES: usize = 500;

/// The versions of one file, from the newest to the oldest.
struct Shelf<'a> {
    /// Nothing for the mod loader, which has one version to choose.
    newer: Option<Newer<'a>>,
    /// Their places in the list of candidates.
    options: Vec<usize>,
    /// Older ones that weren't looked at yet, once they are known.
    rest: Option<VecDeque<Version>>,
}

/// Which option is used on each shelf, or nothing to leave the file as it is.
type State = Vec<Option<usize>>;

struct Search<'a> {
    api: &'a Api,
    cache: &'a Path,
    progress: Progress<'a>,
    check: Check,
    shelves: Vec<Shelf<'a>>,
}

/// Chooses a version for every candidate, so that as many as possible can be used
/// and each is as new as possible. Leaves one candidate for each file in the check,
/// and returns which of them work together, and why others were passed over.
pub(super) async fn choose(
    api: &Api,
    check: Check,
    sources: Vec<Option<Newer<'_>>>,
    cache: &Path,
    progress: Progress<'_>,
) -> Result<(Check, Selection, HashMap<String, Passed>)> {
    let best = check.best();
    let shelves = sources.into_iter().enumerate();
    let mut search = Search {
        api,
        cache,
        progress,
        check,
        shelves: shelves
            .map(|(i, newer)| Shelf {
                newer,
                options: vec![i],
                rest: None,
            })
            .collect(),
    };
    let all = 0..search.shelves.len();
    let mut state: State = all
        .clone()
        .map(|i| best.contains(&i).then_some(0))
        .collect();
    for i in all.clone() {
        // Older mods aren't worth it just for a newer mod loader.
        if state[i].is_none()
            && search.shelves[i].newer.is_some()
            && let Some(better) = search.include(&state, i).await?
        {
            state = better;
        }
    }
    search.raise(&mut state);

    let passed = all.filter_map(|i| Some((search.key(i), search.passed(&state, i)?)));
    let passed = passed.collect();
    let mut chosen = Selection::new();
    let mut candidates = Vec::new();
    for (i, level) in state.iter().enumerate() {
        if level.is_some() {
            chosen.insert(i);
        }
        let option = search.shelves[i].options[level.unwrap_or(0)];
        candidates.push(search.check.plan.candidates[option].clone());
    }
    search.check.plan.candidates = candidates;
    Ok((search.check, chosen, passed))
}

/// What happened to the newest version of a file.
pub(super) enum Passed {
    /// An older one is used instead.
    For(NewerVersion),
    /// It is still the one to report, after trying this many older ones.
    Tried(usize),
}

impl Search<'_> {
    /// Finds the newest versions with which this file can be updated too. Every
    /// problem means that one of the files involved needs another version, so only
    /// those are changed, and the smallest steps back are tried first.
    async fn include(&mut self, state: &State, shelf: usize) -> Result<Option<State>> {
        let mut start = state.clone();
        start[shelf] = Some(0);
        let mut seen = HashSet::from([start.clone()]);
        let mut queue = BinaryHeap::from([Reverse((steps_back(&start), start))]);
        for _ in 0..MOST_TRIES {
            let Some(Reverse((_, state))) = queue.pop() else {
                break;
            };
            let suspects = match self.blocked(&state) {
                Some(blocked) => vec![blocked],
                None => match self.check.fatal(&self.selection(&state)).first() {
                    Some(problem) => self.suspects(&state, problem),
                    None => return Ok(Some(state)),
                },
            };
            for suspect in suspects {
                let level = state[suspect].map_or(0, |level| level + 1);
                if !self.has(suspect, level).await? {
                    continue;
                }
                let mut next = state.clone();
                next[suspect] = Some(level);
                if seen.insert(next.clone()) {
                    queue.push(Reverse((steps_back(&next), next)));
                }
            }
        }
        Ok(None)
    }

    /// Goes back to newer versions where what stood in the way is gone by now.
    fn raise(&self, state: &mut State) {
        while let Some(better) = self.raised(state) {
            *state = better;
        }
    }

    fn raised(&self, state: &State) -> Option<State> {
        for (i, level) in state.iter().enumerate() {
            for newer in 0..level.unwrap_or(0) {
                let mut next = state.clone();
                next[i] = Some(newer);
                if self.works(&next) {
                    return Some(next);
                }
            }
        }
        None
    }

    fn passed(&self, state: &State, shelf: usize) -> Option<Passed> {
        let level = match state[shelf] {
            Some(0) => return None,
            Some(_) => 0,
            None => return Some(Passed::Tried(self.shelves[shelf].options.len() - 1)),
        };
        let newest = &self.check.plan.candidates[self.shelves[shelf].options[level]];
        let mut with = state.clone();
        with[shelf] = Some(level);
        let reason = newest.blocked.clone().or_else(|| {
            let problems = self.check.fatal(&self.selection(&with));
            problems.into_iter().next().map(|p| p.text)
        });
        Some(Passed::For(NewerVersion {
            version: new_version(newest),
            reason: reason.unwrap_or_default(),
        }))
    }

    fn key(&self, shelf: usize) -> String {
        let first = self.shelves[shelf].options[0];
        self.check.plan.candidates[first].key.clone()
    }

    fn selection(&self, state: &State) -> Selection {
        let used = state.iter().zip(&self.shelves);
        used.filter_map(|(level, shelf)| Some(shelf.options[(*level)?]))
            .collect()
    }

    fn blocked(&self, state: &State) -> Option<usize> {
        let is_blocked = |i: &usize| {
            let option = state[*i].map(|level| self.shelves[*i].options[level]);
            option.is_some_and(|o| self.check.plan.candidates[o].blocked.is_some())
        };
        (0..state.len()).find(is_blocked)
    }

    fn works(&self, state: &State) -> bool {
        self.blocked(state).is_none() && self.check.fatal(&self.selection(state)).is_empty()
    }

    fn suspects(&self, state: &State, problem: &Problem) -> Vec<usize> {
        let is_suspect = |i: &usize| {
            let option = self.shelves[*i].options[state[*i].unwrap_or(0)];
            self.check.is_involved(option, problem)
        };
        (0..state.len()).filter(is_suspect).collect()
    }

    /// Whether there is a version this far back. Downloads it if necessary.
    async fn has(&mut self, shelf: usize, level: usize) -> Result<bool> {
        let pack = self.check.plan.pack.clone();
        while self.shelves[shelf].options.len() <= level {
            let Shelf { newer, rest, .. } = &mut self.shelves[shelf];
            let Some((newer, now, newest)) = newer
                .as_ref()
                .and_then(|n| Some((n, n.now.as_ref()?, n.next.as_ref()?)))
            else {
                return Ok(false);
            };
            let rest = match rest {
                Some(rest) => rest,
                None => rest.insert(between(self.api, &pack, newer, now, newest).await?),
            };
            if rest.is_empty() {
                return Ok(false);
            }
            let versions: Vec<Version> = rest.drain(..rest.len().min(AT_ONCE)).collect();
            let mut lookups = Vec::new();
            for version in &versions {
                lookups.push(candidate(
                    self.api, &pack, newer.file, newer.kind, now, version,
                ));
            }
            let candidates: Vec<Candidate> = stream::iter(lookups)
                .buffered(AT_ONCE)
                .try_collect()
                .await?;
            let mut files = to_download(&candidates);
            files.retain(|f| !self.cache.join(&f.path).exists());
            download_all(self.api, &files, self.cache, self.progress).await?;
            for candidate in candidates {
                let place = self.check.add(candidate, self.cache);
                if !self.is_downgrade(place) {
                    self.shelves[shelf].options.push(place);
                }
            }
        }
        Ok(true)
    }

    /// Some authors keep fixing an old version. Those come out later than newer ones.
    fn is_downgrade(&self, option: usize) -> bool {
        let candidate = &self.check.plan.candidates[option];
        let new = candidate.file.as_ref();
        let new = new.and_then(|f| self.check.new.get(&f.sha512)?.as_deref());
        let old = self.check.now.iter().find(|n| n.key == candidate.key);
        let old = old.and_then(|o| o.mods.as_deref());
        let (Some(new), Some(old)) = (new, old) else {
            return false;
        };
        let own = |mods: &[Mod]| mods.iter().find(|m| !m.nested).cloned();
        let (Some(new), Some(old)) = (own(new), own(old)) else {
            return false;
        };
        let (Some(from), Some(to)) = (&old.version, &new.version) else {
            return false;
        };
        new.id == old.id
            && match self.check.plan.pack.loader {
                Loader::Fabric | Loader::Quilt => fabric_compare(to, from).is_lt(),
                _ => is_newer(from, to),
            }
    }
}

fn steps_back(state: &State) -> usize {
    state.iter().flatten().sum()
}

/// The versions between the one in the pack and the newest, newest first.
async fn between(
    api: &Api,
    pack: &Pack,
    newer: &Newer<'_>,
    now: &Version,
    newest: &Version,
) -> Result<VecDeque<Version>> {
    let tags = newer.kind.accepted_tags(pack.loader);
    let mut all: Vec<Version> = api
        .versions_for(&newest.project_id, &pack.minecraft, tags)
        .await?;
    // Someone who uses a test version gets others offered too, after the releases.
    let order = |v: &Version| (is_release(v), v.date_published.clone());
    all.retain(|v| {
        v.fits(&pack.minecraft, tags)
            && (is_release(v) || !is_release(now))
            && v.id != now.id
            && v.date_published > now.date_published
            && order(v) < order(newest)
            && v.main_file()
                .is_some_and(|f| !f.hashes.sha512.eq_ignore_ascii_case(&newer.file.sha512))
    });
    all.sort_by_key(|v| Reverse(order(v)));
    all.truncate(MOST_VERSIONS);
    Ok(all.into())
}
