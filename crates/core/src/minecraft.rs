//! What the names of Minecraft versions mean, also those of snapshots.
//!
//! Only names since the snapshots for 1.17 are understood. Older snapshots had all
//! kinds of names, and hardly anyone plays them.

/// In the order they come out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Snapshot,
    PreRelease,
    Candidate,
    Release,
}

/// Versions sort from old to new.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Parsed {
    /// The release that it is, or leads to.
    release: [u32; 3],
    stage: Stage,
    /// The number of the snapshot, or its year, week and letter.
    build: Vec<u32>,
}

/// The first release with snapshots that are understood.
const FIRST: [u32; 3] = [1, 17, 0];
const FIRST_WEEK: (u32, u32) = (20, 45);

/// The last snapshot of each release, by year and week. From Fabric Loader's
/// `McVersionLookup`. Since 26.1, the name of a snapshot has the release in it.
const WEEKLY: [((u32, u32), &str); 18] = [
    ((21, 20), "1.17"),
    ((21, 44), "1.18"),
    ((22, 7), "1.18.2"),
    ((22, 19), "1.19"),
    ((22, 24), "1.19.1"),
    ((22, 52), "1.19.3"),
    ((23, 7), "1.19.4"),
    ((23, 18), "1.20"),
    ((23, 35), "1.20.2"),
    ((23, 46), "1.20.3"),
    ((24, 14), "1.20.5"),
    ((24, 21), "1.21"),
    ((24, 40), "1.21.2"),
    ((24, 52), "1.21.4"),
    ((25, 10), "1.21.5"),
    ((25, 21), "1.21.6"),
    ((25, 37), "1.21.9"),
    ((25, 52), "1.21.11"),
];

fn numbers(release: &str) -> Option<[u32; 3]> {
    let mut all = [0; 3];
    for (i, part) in release.split('.').enumerate() {
        *all.get_mut(i)? = part.parse().ok()?;
    }
    Some(all)
}

/// The release that a version is or leads to: 1.21.6 for 25w15a.
pub fn release_of(minecraft: &str) -> Option<&str> {
    if let Some((year, week, _)) = weekly(minecraft) {
        // Before that, they were for other releases.
        if (year, week) < FIRST_WEEK {
            return None;
        }
        let found = WEEKLY.iter().find(|(last, _)| (year, week) <= *last);
        return found.map(|(_, release)| *release);
    }
    let release = minecraft.split('-').next()?;
    numbers(release).map(|_| release)
}

/// The year, week and letter of a name such as `25w15a`.
fn weekly(minecraft: &str) -> Option<(u32, u32, char)> {
    let (year, rest) = minecraft.split_once('w')?;
    let (week, letter) = rest.split_at_checked(2)?;
    let mut letters = letter.chars();
    let (letter, None) = (letters.next()?, letters.next()) else {
        return None;
    };
    let letter = letter.is_ascii_lowercase().then_some(letter)?;
    Some((year.parse().ok()?, week.parse().ok()?, letter))
}

fn parse(minecraft: &str) -> Option<Parsed> {
    let release = numbers(release_of(minecraft)?)?;
    let (stage, build) = if let Some((year, week, letter)) = weekly(minecraft) {
        (Stage::Snapshot, vec![year, week, letter as u32])
    } else if let Some((_, rest)) = minecraft.split_once('-') {
        // 26.4-pre-1 now, and 1.21.6-pre1 before that.
        let stages = [
            ("snapshot", Stage::Snapshot),
            ("pre", Stage::PreRelease),
            ("rc", Stage::Candidate),
        ];
        let (number, stage) = stages
            .iter()
            .find_map(|(name, stage)| Some((rest.strip_prefix(name)?, *stage)))?;
        let number = number.strip_prefix('-').unwrap_or(number);
        (stage, vec![number.parse().ok()?])
    } else {
        (Stage::Release, Vec::new())
    };
    (stage == Stage::Release || release >= FIRST).then_some(Parsed {
        release,
        stage,
        build,
    })
}

/// Whether this is a snapshot, pre-release or release candidate with a name that
/// is understood.
pub fn is_snapshot(minecraft: &str) -> bool {
    parse(minecraft).is_some_and(|version| version.stage != Stage::Release)
}

/// Whether a version is older than another one. Nothing if that can't be told.
pub fn is_older(minecraft: &str, than: &str) -> Option<bool> {
    Some(parse(minecraft)? < parse(than)?)
}

/// The version as Fabric and Quilt compare it with what a mod asks for. Nothing
/// if that can't be told.
pub fn for_mods(minecraft: &str) -> Option<String> {
    let version = parse(minecraft)?;
    let release = release_of(minecraft)?;
    if let Some((year, week, letter)) = weekly(minecraft) {
        return Some(format!("{release}-alpha.{year}.{week}.{letter}"));
    }
    let old_names = version.release[0] == 1;
    let stage = match version.stage {
        Stage::Release => return Some(minecraft.to_owned()),
        Stage::Snapshot => "alpha",
        Stage::PreRelease if old_names => "beta",
        Stage::PreRelease => "pre",
        Stage::Candidate => "rc",
    };
    Some(format!("{release}-{stage}.{}", version.build[0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_snapshots_like_fabric() {
        for (minecraft, name) in [
            ("1.21.1", Some("1.21.1")),
            ("26.4", Some("26.4")),
            ("25w15a", Some("1.21.6-alpha.25.15.a")),
            ("24w03b", Some("1.20.5-alpha.24.3.b")),
            ("1.21.6-pre1", Some("1.21.6-beta.1")),
            ("1.21.11-rc2", Some("1.21.11-rc.2")),
            ("26.4-snapshot-10", Some("26.4-alpha.10")),
            ("26.4-pre-1", Some("26.4-pre.1")),
            ("26.4.1-rc-4", Some("26.4.1-rc.4")),
            ("24w14potato", None),
            ("20w14infinite", None),
            ("1.14-pre1", None),
            ("19w34a", None),
            ("odd", None),
        ] {
            assert_eq!(for_mods(minecraft).as_deref(), name, "{minecraft}");
        }
    }

    #[test]
    fn knows_the_order() {
        let sorted = [
            "1.20.1",
            "24w14a",
            "1.20.5-rc1",
            "1.20.5",
            "25w14a",
            "25w15a",
            "25w15b",
            "1.21.6-pre2",
            "1.21.6",
            "1.21.10",
            "26.4-snapshot-2",
            "26.4-snapshot-10",
            "26.4-pre-3",
            "26.4-rc-1",
            "26.4",
            "26.4.1-rc-1",
        ];
        for (i, a) in sorted.iter().enumerate() {
            for b in &sorted[i + 1..] {
                assert_eq!(is_older(a, b), Some(true), "{a} {b}");
                assert_eq!(is_older(b, a), Some(false), "{b} {a}");
            }
            assert_eq!(is_older(a, a), Some(false));
            let release = a.chars().all(|c| c.is_ascii_digit() || c == '.');
            assert_eq!(is_snapshot(a), !release, "{a}");
        }
        assert_eq!(is_older("odd", "1.21"), None);
    }
}
