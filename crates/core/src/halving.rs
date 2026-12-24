//! Works out which mods to play with next to find the one that causes a problem.
//!
//! The mods stand in a line in which everything a mod needs comes before it, so
//! the first so many of them always work together. With none of them the problem
//! isn't there and with all of them it is, so somewhere along the line there is a
//! mod that brings it in. Every answer halves the part where that can be. This
//! also works when the problem needs two mods: it ends at the last one of the two.

use std::{
    cmp::Reverse,
    collections::{BTreeSet, HashMap},
};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Happens,
    Fine,
    /// Something else went wrong, so this says nothing about the problem.
    Other,
}

/// One or more mods that can only be used together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Unit {
    mods: Vec<usize>,
    /// Places in the line of everything it needs, also through other mods.
    needs: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    units: Vec<Unit>,
    /// Where to split first: right before the mods that a crash pointed at.
    first: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// Halve the mods that can still be the cause.
    Halve,
    /// Check that the problem is gone without the mod that was found.
    Without,
    /// Check that the problem isn't there without any mods.
    NoMods,
}

/// Something to play. All mods are numbers from [`Line::new`].
#[derive(Debug, PartialEq, Eq)]
pub struct Try {
    pub goal: Goal,
    pub on: BTreeSet<usize>,
    /// Mods that can still be the cause.
    pub possible: Vec<usize>,
    /// About how many tries are left, with this one.
    pub left: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Found {
        mods: Vec<usize>,
        /// Mods of which one is to blame as well, when that is all there is to know.
        one_of: Vec<usize>,
        /// Whether the problem was seen to be gone without them.
        sure: bool,
    },
    /// It also happens without any mods.
    NotAMod,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    Try(Try),
    Done(Outcome),
}

impl Line {
    /// `needs` has, for every mod, the mods it doesn't work without.
    pub fn new(needs: &[Vec<usize>], suspects: &[usize]) -> Self {
        let all: Vec<BTreeSet<usize>> = (0..needs.len()).map(|m| reach(needs, m)).collect();
        let suspected = |m: usize| suspects.iter().any(|s| all[m].contains(s));
        // A mod always reaches more than what it needs does, except when they need
        // each other. Then both reach the same.
        let mut order: Vec<usize> = (0..needs.len()).collect();
        order.sort_by_key(|&m| (suspected(m), all[m].len(), m));

        let mut units: Vec<Unit> = Vec::new();
        let mut place = vec![0; needs.len()];
        let mut placed = vec![false; needs.len()];
        for &m in &order {
            if placed[m] {
                continue;
            }
            let together = all[m].iter().copied().filter(|o| all[*o].contains(&m));
            let mods: Vec<usize> = together.collect();
            for &o in &mods {
                place[o] = units.len();
                placed[o] = true;
            }
            let others = all[m].iter().filter(|o| !mods.contains(o));
            let needs: BTreeSet<usize> = others.map(|&o| place[o]).collect();
            units.push(Unit {
                mods,
                needs: needs.into_iter().collect(),
            });
        }
        let tail = units.iter().filter(|u| suspected(u.mods[0])).count();
        let useful = tail > 0 && tail * 2 <= units.len();
        Self {
            first: useful.then(|| units.len() - tail),
            units,
        }
    }

    /// What to do after these answers, of which the first one is the oldest.
    pub fn next(&self, answers: &[Answer]) -> Next {
        let mut replay = Replay {
            line: self,
            answers: answers.iter(),
            asked: HashMap::new(),
        };
        match self.walk(&mut replay) {
            Ok(outcome) => Next::Done(outcome),
            Err(next) => Next::Try(next),
        }
    }

    /// Everything that has to be off when these mods are off, with themselves.
    pub fn with_dependents(&self, mods: &[usize]) -> Vec<usize> {
        let is_gone = |u: &Unit| u.mods.iter().any(|m| mods.contains(m));
        let gone = |place: &usize| is_gone(&self.units[*place]);
        let units = self.units.iter();
        units
            .filter(|u| is_gone(u) || u.needs.iter().any(gone))
            .flat_map(|u| u.mods.iter().copied())
            .collect()
    }

    fn walk(&self, replay: &mut Replay) -> Result<Outcome, Try> {
        let mut line: Vec<usize> = (0..self.units.len()).collect();
        let mut found = Vec::new();
        let mut fine_without_mods = false;
        loop {
            // The problem isn't there with the first `low`, but it is with `high`.
            let (mut low, mut high) = (0, line.len());
            let mut skipped = Vec::new();
            while high - low > 1 {
                let first = self.first.filter(|_| replay.asked.is_empty());
                let Some(cut) = first.or_else(|| split(low, high, &skipped)) else {
                    return Ok(Outcome::Found {
                        mods: self.mods(&found),
                        one_of: self.mods(&line[low..high]),
                        sure: false,
                    });
                };
                match replay.ask(Goal::Halve, &line[..cut], &line[low..high])? {
                    Answer::Happens => high = cut,
                    Answer::Fine => low = cut,
                    Answer::Other => skipped.push(cut),
                }
            }
            let cause = line[low];
            found.push(cause);
            let mut rest = line.clone();
            rest.retain(|&u| u != cause && !self.units[u].needs.contains(&cause));
            let answer = replay.ask(Goal::Without, &rest, &[cause])?;
            if answer != Answer::Happens {
                return Ok(Outcome::Found {
                    mods: self.mods(&found),
                    one_of: Vec::new(),
                    sure: answer == Answer::Fine,
                });
            }
            // Either there is more than one cause, or the mods have nothing to do
            // with it. That is only still open when nothing ever went well.
            fine_without_mods |= low > 0;
            if !fine_without_mods {
                if replay.ask(Goal::NoMods, &[], &line)? == Answer::Happens {
                    return Ok(Outcome::NotAMod);
                }
                fine_without_mods = true;
            }
            if rest.is_empty() {
                return Ok(Outcome::NotAMod);
            }
            line = rest;
        }
    }

    fn mods(&self, units: &[usize]) -> Vec<usize> {
        let mods = units.iter().flat_map(|u| &self.units[*u].mods);
        mods.copied().collect()
    }
}

/// Goes through the answers again from the start, so that they are all there is
/// to remember, and taking one back is easy.
struct Replay<'a> {
    line: &'a Line,
    answers: std::slice::Iter<'a, Answer>,
    asked: HashMap<Vec<usize>, Answer>,
}

impl Replay<'_> {
    fn ask(&mut self, goal: Goal, on: &[usize], possible: &[usize]) -> Result<Answer, Try> {
        if let Some(answer) = self.asked.get(on) {
            return Ok(*answer);
        }
        let Some(answer) = self.answers.next() else {
            let halvings = possible.len().next_power_of_two().ilog2() as usize;
            return Err(Try {
                goal,
                on: self.line.mods(on).into_iter().collect(),
                possible: self.line.mods(possible),
                left: if goal == Goal::Halve { halvings + 1 } else { 1 },
            });
        };
        self.asked.insert(on.to_vec(), *answer);
        Ok(*answer)
    }
}

/// The place farthest from both ends and from places that didn't work out, as
/// their neighbours probably don't either. At first that is the middle.
fn split(low: usize, high: usize, skipped: &[usize]) -> Option<usize> {
    let room = |cut: usize| {
        let others = skipped.iter().copied().chain([low, high]);
        others.map(|other| cut.abs_diff(other)).min()
    };
    let open = (low + 1..high).filter(|cut| !skipped.contains(cut));
    open.max_by_key(|&cut| (room(cut), Reverse(cut)))
}

/// A mod and everything it needs, also through other mods.
fn reach(needs: &[Vec<usize>], from: usize) -> BTreeSet<usize> {
    let mut found = BTreeSet::from([from]);
    let mut queue = vec![from];
    while let Some(next) = queue.pop() {
        queue.extend(needs[next].iter().copied().filter(|n| found.insert(*n)));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays a game in which `happens` decides how each try goes.
    fn play(line: &Line, happens: impl Fn(&BTreeSet<usize>) -> Answer) -> (Outcome, usize) {
        let mut answers = Vec::new();
        loop {
            match line.next(&answers) {
                Next::Done(outcome) => return (outcome, answers.len()),
                Next::Try(next) => answers.push(happens(&next.on)),
            }
            assert!(answers.len() < 1000, "it never ends");
        }
    }

    fn with(cause: &[usize]) -> impl Fn(&BTreeSet<usize>) -> Answer {
        move |on| match cause.iter().all(|m| on.contains(m)) {
            true => Answer::Happens,
            false => Answer::Fine,
        }
    }

    fn found(mods: &[usize]) -> Outcome {
        Outcome::Found {
            mods: mods.to_vec(),
            one_of: Vec::new(),
            sure: true,
        }
    }

    /// Needs that look random but are the same every time.
    fn tangle(count: usize, mut seed: usize) -> Vec<Vec<usize>> {
        let mut roll = |below: usize| {
            seed = (seed * 1_103_515_245 + 12_345) % (1 << 31);
            (seed >> 8) % below
        };
        let mut some = |_| (0..roll(3)).map(|_| roll(count)).collect();
        (0..count).map(&mut some).collect()
    }

    #[test]
    fn finds_every_single_cause_quickly() {
        for count in 1..40 {
            let line = Line::new(&vec![Vec::new(); count], &[]);
            for cause in 0..count {
                let (outcome, tries) = play(&line, with(&[cause]));
                assert_eq!(outcome, found(&[cause]));
                let most = count.next_power_of_two().ilog2() as usize + 1;
                assert!(tries <= most, "{tries} tries for {count} mods");
            }
        }
    }

    #[test]
    fn never_leaves_out_what_a_mod_needs() {
        for seed in 1..60 {
            let needs = tangle(12, seed);
            let line = Line::new(&needs, &[seed % 12]);
            for cause in 0..12 {
                let (outcome, _) = play(&line, |on| {
                    for m in on {
                        assert!(needs[*m].iter().all(|n| on.contains(n)));
                    }
                    with(&[cause])(on)
                });
                let Outcome::Found { mods, sure, .. } = outcome else {
                    panic!("nothing found");
                };
                assert!(sure && mods.contains(&cause));
                // Any others are mods that can't be used without each other.
                assert!(mods.iter().all(|m| reach(&needs, *m).contains(&cause)));
                let off = line.with_dependents(&mods);
                for m in (0..12).filter(|m| !off.contains(m)) {
                    assert!(needs[m].iter().all(|n| !off.contains(n)));
                }
            }
        }
    }

    #[test]
    fn finds_problems_between_two_mods() {
        let line = Line::new(&vec![Vec::new(); 20], &[]);
        for (a, b) in [(0, 19), (3, 4), (11, 12), (7, 15)] {
            assert_eq!(play(&line, with(&[a, b])).0, found(&[b]));
        }
    }

    #[test]
    fn finds_two_separate_causes() {
        let line = Line::new(&vec![Vec::new(); 20], &[]);
        let either = |on: &BTreeSet<usize>| match on.contains(&3) || on.contains(&14) {
            true => Answer::Happens,
            false => Answer::Fine,
        };
        assert_eq!(play(&line, either).0, found(&[3, 14]));
    }

    #[test]
    fn sees_when_it_is_not_a_mod() {
        for count in [1, 2, 30] {
            let line = Line::new(&vec![Vec::new(); count], &[]);
            let (outcome, tries) = play(&line, |_| Answer::Happens);
            assert_eq!(outcome, Outcome::NotAMod);
            assert!(tries <= 8);
        }
    }

    #[test]
    fn starts_with_what_the_crash_points_at() {
        // Mod 9 needs mod 2, so it has to go along.
        let mut needs = vec![Vec::new(); 10];
        needs[9] = vec![2];
        let line = Line::new(&needs, &[2]);
        let Next::Try(first) = line.next(&[]) else {
            panic!("no first try");
        };
        assert_eq!(first.on, BTreeSet::from([0, 1, 3, 4, 5, 6, 7, 8]));
        assert_eq!(play(&line, with(&[9])), (found(&[9]), 2));
        assert_eq!(play(&line, with(&[2])).0, found(&[2]));
        assert_eq!(play(&line, with(&[5])).0, found(&[5]));
    }

    #[test]
    fn works_around_tries_that_say_nothing() {
        let line = Line::new(&vec![Vec::new(); 16], &[]);
        // Mod 6 doesn't start without mod 9, and doesn't say so.
        let odd = |on: &BTreeSet<usize>| match on.contains(&6) && !on.contains(&9) {
            true => Answer::Other,
            false => with(&[12])(on),
        };
        assert_eq!(play(&line, odd).0, found(&[12]));
        let (outcome, _) = play(&line, |_| Answer::Other);
        let all: Vec<usize> = (0..16).collect();
        assert_eq!(
            outcome,
            Outcome::Found {
                mods: Vec::new(),
                one_of: all,
                sure: false
            }
        );
    }
}
