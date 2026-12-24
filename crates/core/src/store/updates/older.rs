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
/// How many mods can hold back others before it isn't worth explaining.
const MOST_BLOCKERS: usize = 6;
/// Fewer updates than this are clear enough on their own.
const WORTH_A_GROUP: usize = 2;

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

pub(super) struct Outcome {
    /// With one candidate for each file.
    pub check: Check,
    /// Which of those work together.
    pub chosen: Selection,
    /// Why the newest versions were passed over, by key.
    pub passed: HashMap<String, Passed>,
    /// In the same order as the first groups in the plan.
    pub held_back: Vec<HeldBack>,
}

/// Chooses a version for every candidate, so that as many as possible can be used
/// and each is as new as possible.
pub(super) async fn choose(
    api: &Api,
    check: Check,
    sources: Vec<Option<Newer<'_>>>,
    cache: &Path,
    progress: Progress<'_>,
) -> Result<Outcome> {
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
    let (groups, held_back) = search.held_back(&state).await?;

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
    search.check.plan.groups = groups;
    Ok(Outcome {
        check: search.check,
        chosen,
        passed,
        held_back,
    })
}

/// A way to get updates that are held back.
struct Way {
    group: Group,
    held: HeldBack,
    /// The files that have to catch up.
    behind: Vec<String>,
    /// The files that clash with the one that is off.
    clashing: Vec<String>,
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
                // One that had to go back before can be the newest again now that
                // others change too.
                let levels = match state[suspect] {
                    None => vec![0],
                    Some(0) => vec![1],
                    Some(level) => vec![0, level + 1],
                };
                for level in levels {
                    let mut next = state.clone();
                    next[suspect] = Some(level);
                    if !seen.contains(&next) && self.has(suspect, level).await? {
                        seen.insert(next.clone());
                        queue.push(Reverse((steps_back(&next), next)));
                    }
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

    /// Finds the mods that keep others from being updated, because they don't work
    /// with the newest versions yet, and what can be updated without them.
    async fn held_back(&mut self, state: &State) -> Result<(Vec<Group>, Vec<HeldBack>)> {
        let mut stuck: Vec<usize> = (0..state.len())
            .filter(|i| state[*i].is_none() && self.shelves[*i].newer.is_some())
            .collect();
        if stuck.len() < WORTH_A_GROUP {
            return Ok(Default::default());
        }
        let blockers = self.blockers(&stuck);
        let mut tries: Vec<Vec<String>> = blockers.iter().map(|b| vec![b.clone()]).collect();
        if blockers.len() > 1 {
            tries.push(blockers);
        }
        let (mut groups, mut held_back, mut others) = (Vec::new(), Vec::new(), Vec::new());
        for off in tries {
            let Some(better) = self.freed(state, &stuck, &off).await? else {
                continue;
            };
            let mut options = vec![self.group(state, &better, off)];
            for other in options[0].clashing.clone() {
                let Some(off) = self.with_dependents(other) else {
                    continue;
                };
                if let Some(better) = self.freed(state, &stuck, &off).await? {
                    let option = self.group(state, &better, off);
                    if option.held.can_switch_off {
                        options.push(option);
                    }
                }
            }
            // The one that has to catch up goes first.
            let is_other = |o: &Way| !o.behind.iter().any(|key| o.group.off.contains(key));
            options.sort_by_key(is_other);
            let mut options = options.into_iter();
            let Some(Way { group, held, .. }) = options.next() else {
                continue;
            };
            stuck.retain(|i| better[*i].is_none() && !group.off.contains(&self.key(*i)));
            groups.push(group);
            held_back.push(held);
            others.push(options);
        }
        for (held, others) in held_back.iter_mut().zip(others) {
            for other in others {
                held.instead.push(Instead {
                    group: groups.len(),
                    off: other.held.off,
                    updates: other.held.updates,
                });
                groups.push(other.group);
            }
        }
        Ok((groups, held_back))
    }

    /// A file with everything that can't do without it. Nothing if that is too much.
    fn with_dependents(&mut self, key: String) -> Option<Vec<String>> {
        let nothing_new = vec![None; self.shelves.len()];
        let mut off = vec![key];
        while let Some(problem) = self.left(&nothing_new, &off).into_iter().next() {
            if off.contains(&problem.by) || off.len() == MOST_BLOCKERS {
                return None;
            }
            off.push(problem.by);
        }
        Some(off)
    }

    /// What works without some files, if that frees enough updates to mention.
    async fn freed(
        &mut self,
        state: &State,
        stuck: &[usize],
        off: &[String],
    ) -> Result<Option<State>> {
        self.check.off = off.iter().cloned().collect();
        let found = self.without(state, stuck).await;
        self.check.off.clear();
        let better = found?;
        let freed = stuck.iter().filter(|i| better[**i].is_some()).count();
        Ok((freed >= WORTH_A_GROUP).then_some(better))
    }

    /// The best that can be done while some files are off.
    async fn without(&mut self, state: &State, stuck: &[usize]) -> Result<State> {
        let mut better = self.on(state);
        for i in stuck {
            if better[*i].is_none()
                && !self.is_off(*i)
                && let Some(found) = self.include(&better, *i).await?
            {
                better = found;
            }
        }
        // Something can need what is off.
        if !self.works(&better) {
            return Ok(vec![None; state.len()]);
        }
        self.raise(&mut better);
        Ok(better)
    }

    /// Files without which everything else could get its newest version.
    fn blockers(&mut self, stuck: &[usize]) -> Vec<String> {
        let mut newest: State = vec![Some(0); self.shelves.len()];
        while let Some(blocked) = self.blocked(&newest) {
            newest[blocked] = None;
        }
        let stuck: HashSet<String> = stuck.iter().map(|i| self.key(*i)).collect();
        let mut off: Vec<String> = Vec::new();
        loop {
            let left = self.left(&newest, &off);
            let Some(problem) = left.first() else {
                break;
            };
            let involved = problem.involved.iter().filter(|key| **key != problem.by);
            let suspects = std::iter::once(&problem.by).chain(involved);
            let mut best = None;
            for key in suspects.filter(|key| *key != LOADER_KEY && !off.contains(key)) {
                let with = [&off[..], std::slice::from_ref(key)].concat();
                // Between two, the one that has to catch up is to blame.
                let rank = (
                    self.left(&newest, &with).len(),
                    *key != problem.behind,
                    stuck.contains(key),
                );
                if best.as_ref().is_none_or(|(least, _)| rank < *least) {
                    best = Some((rank, key.clone()));
                }
            }
            match best {
                Some(((count, ..), key)) if count < left.len() && off.len() < MOST_BLOCKERS => {
                    off.push(key);
                }
                _ => return Vec::new(),
            }
        }
        for key in off.clone() {
            let fewer: Vec<String> = off.iter().filter(|k| **k != key).cloned().collect();
            if self.left(&newest, &fewer).is_empty() {
                off = fewer;
            }
        }
        off
    }

    /// The problems when some files are off.
    fn left(&mut self, state: &State, off: &[String]) -> Vec<Problem> {
        self.check.off = off.iter().cloned().collect();
        let problems = self.check.fatal(&self.selection(&self.on(state)));
        self.check.off.clear();
        problems
    }

    /// Without versions for files that are off.
    fn on(&self, state: &State) -> State {
        let on = state.iter().enumerate();
        on.map(|(i, level)| level.filter(|_| !self.is_off(i)))
            .collect()
    }

    fn group(&mut self, before: &State, better: &State, off: Vec<String>) -> Way {
        // Only what gets better this way. The rest can be updated without it.
        let mut used = better.clone();
        for (new, old) in used.iter_mut().zip(before) {
            if old.is_some() && *new >= *old {
                *new = None;
            }
        }
        if !self.left(&used, &off).is_empty() {
            used.clone_from(better);
        }
        let mut with = used.clone();
        for (i, level) in with.iter_mut().enumerate() {
            if off.contains(&self.key(i)) {
                *level = Some(0);
            }
        }
        let problems = self.check.fatal(&self.selection(&with));
        let problems: Vec<&Problem> = problems
            .iter()
            .filter(|p| off.iter().any(|key| p.involved.contains(key)))
            .collect();
        let mut clashing = Vec::new();
        for key in problems.iter().flat_map(|p| &p.involved) {
            if off.len() == 1 && !off.contains(key) && !clashing.contains(key) {
                clashing.push(key.clone());
            }
        }
        clashing.retain(|key| key != LOADER_KEY);

        let candidates: Vec<Candidate> = self
            .selection(&used)
            .into_iter()
            .map(|option| self.check.plan.candidates[option].clone())
            .collect();
        let listed = &self.check.plan.pack.files;
        let in_pack = |key: &String| listed.iter().find(|f| f.path == *key);
        let title = |key: &String| {
            let now = self.check.now.iter().find(|n| n.key == *key);
            now.map_or_else(|| key.clone(), |n| n.title.clone())
        };
        let mut reasons = Vec::new();
        let mut catch_up: Vec<String> = Vec::new();
        for problem in problems {
            let behind = &problem.behind;
            let mut others = problem.involved.iter().filter(|key| *key != behind);
            let new = others.find_map(|key| candidates.iter().find(|c| c.key == *key));
            if behind != LOADER_KEY && !catch_up.contains(behind) {
                catch_up.push(behind.clone());
            }
            let reason = match new {
                Some(new) if behind != LOADER_KEY => format!(
                    "{} doesn't work with the new version of {} yet ({}).",
                    title(behind),
                    self.check.title(new),
                    new_version(new)
                ),
                _ => problem.text.clone(),
            };
            if !reasons.contains(&reason) {
                reasons.push(reason);
            }
        }
        let updates = candidates.iter();
        let mut updates: Vec<Update> = updates
            .map(|c| self.check.update(c, Risk::Safe, Vec::new()))
            .collect();
        updates.sort_by_key(|u| u.title.to_lowercase());
        if catch_up.is_empty() {
            catch_up.clone_from(&off);
        }
        let held = HeldBack {
            by: catch_up.iter().map(title).collect(),
            off: off.iter().map(title).collect(),
            icon_url: catch_up
                .iter()
                .find_map(|key| in_pack(key)?.icon_url.clone()),
            reasons,
            updates,
            can_switch_off: off.iter().all(|key| in_pack(key).is_some()),
            instead: Vec::new(),
        };
        Way {
            group: Group { off, candidates },
            held,
            behind: catch_up,
            clashing,
        }
    }

    fn is_off(&self, shelf: usize) -> bool {
        self.check.off.contains(&self.key(shelf))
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
            if self.is_off(*i) {
                return false;
            }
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
