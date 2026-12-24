//! Works out whether a set of mods can be used together, going by what the mod
//! files say. Fabric, NeoForge and Forge make the same checks when the game starts.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::Arc,
};

use crate::{
    Dependency, DependencyKind, Loader,
    jar::{Mod, Rule, RuleKind},
    minecraft::for_mods,
    resolve::rejects,
    versions::{Range, fabric_compare},
};

/// Stands for the mod loader where the key of a pack file is expected.
pub const LOADER_KEY: &str = "loader";

/// Newer than any version.
const NEWEST: &str = "999999";

/// One file in the mods folder.
#[derive(Debug, Clone)]
pub struct Installed {
    /// Stays the same when the mod is updated.
    pub key: String,
    pub title: String,
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    /// What Modrinth says about it.
    pub dependencies: Vec<Dependency>,
    /// What the file itself says. Nothing if it couldn't be read.
    pub mods: Option<Arc<Vec<Mod>>>,
}

pub struct Setup<'a> {
    pub minecraft: &'a str,
    pub loader: Loader,
    pub loader_version: &'a str,
    pub installed: Vec<Installed>,
}

/// What makes two problems the same one, so that trouble a pack already had
/// isn't blamed on an update.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProblemId {
    owner: String,
    /// The id of the mod it is about.
    pub target: String,
    kind: RuleKind,
}

#[derive(Debug, Clone)]
pub struct Problem {
    pub id: ProblemId,
    /// The game won't start.
    pub fatal: bool,
    pub text: String,
    /// Key of the file whose rule it is.
    pub by: String,
    /// Key of the file that is too old for the other one.
    pub behind: String,
    /// Keys of the files that could be the cause.
    pub involved: BTreeSet<String>,
}

impl Problem {
    /// Whether something is needed that isn't there at all, in any version.
    pub fn is_missing(&self) -> bool {
        self.id.kind == RuleKind::Needs && self.involved.len() == 1
    }
}

struct Provider<'a> {
    key: &'a str,
    title: &'a str,
    /// Nothing when it is there but its version isn't known.
    version: Option<&'a str>,
}

impl Setup<'_> {
    pub fn problems(&self) -> Vec<Problem> {
        let minecraft = if self.minecraft.contains(|c: char| c.is_ascii_alphabetic()) {
            for_mods(self.minecraft)
        } else {
            Some(self.minecraft.to_owned())
        };
        let providers = self.providers(minecraft.as_deref());
        let chosen = self.chosen_copies();
        let mut seen = HashSet::new();
        let mut problems = Vec::new();
        for file in &self.installed {
            for (i, m) in file.mods.iter().flat_map(|m| m.iter()).enumerate() {
                if m.nested && chosen.get(m.id.as_str()) != Some(&(file.key.as_str(), i)) {
                    continue;
                }
                for rule in &m.rules {
                    let own = m.answers_to(&rule.target);
                    // Which Java is used is up to the launcher.
                    if own || rule.target == "java" {
                        continue;
                    }
                    problems.extend(self.check(file, m, rule, &providers));
                }
            }
            problems.extend(self.declared_clashes(file));
        }
        problems.retain(|p| seen.insert(p.id.clone()));
        problems
    }

    /// Everything that answers to an id, including what the loader brings along.
    /// `minecraft` is what mods compare with, or nothing for an odd snapshot.
    fn providers<'a>(&'a self, minecraft: Option<&'a str>) -> HashMap<&'a str, Vec<Provider<'a>>> {
        let mut map: HashMap<&str, Vec<Provider>> = HashMap::new();
        let mut built_in = |id, title, version| {
            map.entry(id).or_default().push(Provider {
                key: LOADER_KEY,
                title,
                version,
            });
        };
        let version = Some(self.loader_version);
        built_in("minecraft", "Minecraft", minecraft);
        match self.loader {
            Loader::Fabric => {
                built_in("fabricloader", "Fabric Loader", version);
                built_in("fabric-loader", "Fabric Loader", version);
                built_in("mixinextras", "MixinExtras", None);
            }
            Loader::Quilt => {
                built_in("quilt_loader", "Quilt Loader", version);
                built_in("fabricloader", "Fabric Loader", None);
                built_in("fabric-loader", "Fabric Loader", None);
                built_in("mixinextras", "MixinExtras", None);
            }
            Loader::NeoForge => {
                built_in("neoforge", "NeoForge", version);
                // The first NeoForge versions still went by the old name.
                if self.minecraft == "1.20.1" {
                    built_in("forge", "NeoForge", None);
                }
            }
            Loader::Forge => built_in("forge", "Forge", version),
            Loader::Vanilla => {}
        }
        for (id, title, version) in self.stand_ins() {
            built_in(id, title, Some(version));
        }
        for file in &self.installed {
            for m in file.mods.iter().flat_map(|m| m.iter()) {
                let provided = m.provides.iter().map(|(id, version)| (id, version));
                for (id, version) in std::iter::once((&m.id, &m.version)).chain(provided) {
                    map.entry(id).or_default().push(Provider {
                        key: &file.key,
                        title: if m.nested { &m.name } else { &file.title },
                        version: version.as_deref(),
                    });
                }
            }
        }
        map
    }

    /// Older versions that count as present too. When a small Minecraft update broke
    /// next to nothing, NeoForge and Forge also accept mods made for the version
    /// before it. This is the list in their `VersionSupportMatrix`.
    fn stand_ins(&self) -> &'static [(&'static str, &'static str, &'static str)] {
        match (self.loader, self.minecraft) {
            (Loader::NeoForge, "1.21.1") => &[
                ("minecraft", "Minecraft", "1.21"),
                ("neoforge", "NeoForge", "21.0.166"),
            ],
            (Loader::NeoForge, "1.21.8") => &[
                ("minecraft", "Minecraft", "1.21.7"),
                ("neoforge", "NeoForge", "21.7.26-beta"),
            ],
            (Loader::Forge, "1.21.1") => &[
                ("minecraft", "Minecraft", "1.21"),
                ("forge", "Forge", "51.0.33"),
            ],
            (Loader::Forge, "1.20.1") => &[("forge", "Forge", "47.1.79")],
            (Loader::Forge, "1.19.2") => &[
                ("minecraft", "Minecraft", "1.19.1"),
                ("forge", "Forge", "42.0.9"),
            ],
            _ => &[],
        }
    }

    /// Which copy of each mod is used when there are several: the newest.
    fn chosen_copies(&self) -> HashMap<&str, (&str, usize)> {
        let mut best: HashMap<&str, (&str, usize, &str)> = HashMap::new();
        for file in &self.installed {
            for (i, m) in file.mods.iter().flat_map(|m| m.iter()).enumerate() {
                let version = m.version.as_deref().unwrap_or_default();
                let better = |old: &str| {
                    let order = fabric_compare(version, old);
                    order.is_gt() || order.is_eq() && !m.nested
                };
                if best.get(m.id.as_str()).is_none_or(|b| better(b.2)) {
                    best.insert(&m.id, (&file.key, i, version));
                }
            }
        }
        best.into_iter().map(|(id, b)| (id, (b.0, b.1))).collect()
    }

    fn check(
        &self,
        file: &Installed,
        m: &Mod,
        rule: &Rule,
        providers: &HashMap<&str, Vec<Provider<'_>>>,
    ) -> Option<Problem> {
        let there = providers.get(rule.target.as_str());
        let there = there.map(Vec::as_slice).unwrap_or_default();
        // Unknown versions and unreadable ranges get the benefit of the doubt.
        let within = |range: &Range, p: &Provider, unknown: bool| {
            let known = p.version.and_then(|v| range.contains(v));
            known.unwrap_or(unknown)
        };
        let fits = |p: &Provider, unknown: bool| within(&rule.range, p, unknown);
        let excused = rule.unless.iter().any(|(id, range)| {
            let mut others = providers.get(id.as_str()).into_iter().flatten();
            others.any(|p| within(range, p, true))
        });
        let wrong = match rule.kind {
            RuleKind::Needs => !there.iter().any(|p| fits(p, true)),
            RuleKind::NeedsIfPresent => !there.is_empty() && !there.iter().any(|p| fits(p, true)),
            RuleKind::Breaks | RuleKind::Discourages => {
                !there.is_empty() && there.iter().all(|p| fits(p, false))
            }
        };
        if !wrong || excused {
            return None;
        }

        let owner = if m.nested && m.name != file.title {
            format!("{} (part of {})", m.name, file.title)
        } else {
            file.title.clone()
        };
        let target = there.first().map_or(rule.target.as_str(), |p| p.title);
        let found = match rule.target.as_str() {
            "minecraft" => Some(self.minecraft),
            _ => there.iter().find_map(|p| p.version),
        };
        let wanted = named(target, &rule.range);
        let text = match (rule.kind, found) {
            (RuleKind::Breaks, Some(v)) => {
                format!("{owner} doesn't work with {wanted}. This pack would have {v}.")
            }
            (RuleKind::Breaks, None) => format!("{owner} doesn't work with {wanted}."),
            (RuleKind::Discourages, _) => format!("{owner} can have problems with {wanted}."),
            (_, Some(v)) => format!("{owner} needs {wanted}. This pack would have {v}."),
            (_, None) if there.is_empty() => {
                format!("{owner} needs {wanted}, which isn't in this pack.")
            }
            (_, None) => format!("{owner} needs {wanted}."),
        };
        // Would the newest version there can be solve it?
        let newest = rule.range.contains(NEWEST);
        let target_is_old = match rule.kind {
            RuleKind::Needs | RuleKind::NeedsIfPresent => newest == Some(true),
            RuleKind::Breaks | RuleKind::Discourages => newest == Some(false),
        };
        let old = there.first().filter(|_| target_is_old).map(|p| p.key);
        let involved = there.iter().map(|p| p.key.to_owned());
        Some(Problem {
            id: ProblemId {
                owner: format!("{}/{}", file.key, m.id),
                target: rule.target.clone(),
                kind: rule.kind,
            },
            fatal: rule.kind != RuleKind::Discourages,
            text,
            by: file.key.clone(),
            behind: old.unwrap_or(&file.key).to_owned(),
            involved: involved.chain([file.key.clone()]).collect(),
        })
    }

    /// Authors can also mark mods as incompatible on Modrinth itself.
    fn declared_clashes(&self, file: &Installed) -> Vec<Problem> {
        let clash = |d: &Dependency| d.kind == DependencyKind::Incompatible;
        if !file.dependencies.iter().any(clash) {
            return Vec::new();
        }
        let others = self.installed.iter().filter(|o| o.key != file.key);
        others
            .filter(|other| {
                let version = other.version_id.as_ref();
                rejects(&file.dependencies, version, other.project_id.as_ref())
            })
            .map(|other| Problem {
                id: ProblemId {
                    owner: file.key.clone(),
                    target: other.key.clone(),
                    kind: RuleKind::Breaks,
                },
                fatal: true,
                text: format!("{} says it doesn't work with {}.", file.title, other.title),
                by: file.key.clone(),
                behind: file.key.clone(),
                involved: BTreeSet::from([file.key.clone(), other.key.clone()]),
            })
            .collect()
    }
}

fn named(target: &str, range: &Range) -> String {
    format!("{target} {}", range.describe())
        .trim_end()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_snapshot_counts_as_the_release_it_leads_to() {
        let problems = |minecraft: &str, range: &str| {
            let rule = Rule {
                kind: RuleKind::Needs,
                target: "minecraft".into(),
                range: Range::Fabric(vec![range.into()]),
                unless: Vec::new(),
            };
            let one = Mod {
                id: "a".into(),
                name: "A".into(),
                version: None,
                provides: Vec::new(),
                rules: vec![rule],
                nested: false,
            };
            let setup = Setup {
                minecraft,
                loader: Loader::Fabric,
                loader_version: "0.17.0",
                installed: vec![Installed {
                    key: "a".into(),
                    title: "A".into(),
                    project_id: None,
                    version_id: None,
                    dependencies: Vec::new(),
                    mods: Some(Arc::new(vec![one])),
                }],
            };
            let all = setup.problems().into_iter();
            all.map(|p| p.text).collect::<Vec<_>>()
        };
        for (minecraft, range) in [
            ("25w15a", ">=1.21.5"),
            ("25w15a", ">=1.21.6-"),
            ("26.4-snapshot-3", ">=26.3"),
            ("24w14potato", ">=1.21"),
            ("1.21.1", "1.21.x"),
        ] {
            assert!(problems(minecraft, range).is_empty(), "{minecraft}");
        }
        assert_eq!(
            problems("26.4-snapshot-3", ">=26.4"),
            ["A needs Minecraft 26.4 or newer. This pack would have 26.4-snapshot-3."]
        );
    }
}
