//! Version ranges as the mod loaders themselves understand them. The results have
//! to match the loaders exactly, so these follow their code instead of using a
//! general semver library: Fabric Loader's `SemanticVersionImpl` and
//! `VersionPredicateParser`, and Maven's `ComparableVersion` for NeoForge and Forge.

use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Range {
    /// Matches when any of the predicates does.
    Fabric(Vec<String>),
    Maven(String),
}

impl Range {
    /// Whether a version is in the range, or nothing if the range makes no sense.
    pub fn contains(&self, version: &str) -> Option<bool> {
        match self {
            Range::Fabric(any_of) => {
                if any_of.is_empty() {
                    return Some(true);
                }
                let version = Fabric::parse(version);
                let results: Option<Vec<bool>> =
                    any_of.iter().map(|p| fabric_matches(p, &version)).collect();
                Some(results?.contains(&true))
            }
            Range::Maven(range) => maven_contains(range, version),
        }
    }

    /// For example "2.0 or newer". Empty when any version will do.
    pub fn describe(&self) -> String {
        match self {
            Range::Fabric(any_of) => {
                if any_of.iter().any(|p| matches!(p.trim(), "" | "*")) {
                    return String::new();
                }
                let parts: Vec<String> = any_of.iter().map(|p| describe_fabric(p)).collect();
                parts.join(" or ")
            }
            Range::Maven(range) => describe_maven(range),
        }
    }
}

fn describe_fabric(predicate: &str) -> String {
    let terms: Vec<&str> = predicate.split_whitespace().collect();
    match terms[..] {
        [term] => describe_term(term),
        [low, high] => {
            let from = low.strip_prefix(">=").map(tidy);
            let exact = from.filter(|low| high.strip_prefix("<=").map(tidy) == Some(*low));
            exact.map_or_else(
                || format!("{} and {}", describe_term(low), describe_term(high)),
                str::to_owned,
            )
        }
        _ => {
            let all: Vec<String> = terms.iter().map(|t| describe_term(t)).collect();
            all.join(" and ")
        }
    }
}

/// A trailing "-" only means that test versions count too.
fn tidy(version: &str) -> &str {
    version.trim_end_matches('-')
}

fn describe_term(term: &str) -> String {
    if let Some(v) = term.strip_prefix(">=") {
        format!("{} or newer", tidy(v))
    } else if let Some(v) = term.strip_prefix("<=") {
        format!("{} or older", tidy(v))
    } else if let Some(v) = term.strip_prefix('>') {
        format!("newer than {}", tidy(v))
    } else if let Some(v) = term.strip_prefix('<') {
        format!("older than {}", tidy(v))
    } else if let Some(v) = term.strip_prefix('=') {
        v.to_owned()
    } else if let Some(v) = term.strip_prefix('~') {
        describe_same(v, 2)
    } else if let Some(v) = term.strip_prefix('^') {
        describe_same(v, 1)
    } else {
        term.to_owned()
    }
}

/// At least this version, with the same first numbers.
fn describe_same(version: &str, same: usize) -> String {
    let version = tidy(version);
    let main = version.split(['-', '+']).next().unwrap_or_default();
    let numbers: Vec<&str> = main.split('.').collect();
    let start = numbers[..same.min(numbers.len())].join(".");
    if main == version && numbers.iter().skip(same).all(|n| *n == "0") {
        format!("{start}.x")
    } else {
        format!("{start}.x, from {version}")
    }
}

fn describe_maven(range: &str) -> String {
    let range = range.trim();
    let inner = range
        .strip_prefix(['[', '('])
        .and_then(|r| r.strip_suffix([']', ')']));
    let Some(inner) = inner else {
        // A bare version is only a recommendation.
        return String::new();
    };
    match inner.split(',').map(str::trim).collect::<Vec<_>>()[..] {
        [exact] => exact.to_owned(),
        ["", ""] => String::new(),
        [low, ""] if range.starts_with('[') => format!("{low} or newer"),
        [low, ""] => format!("newer than {low}"),
        ["", high] if range.ends_with(']') => format!("{high} or older"),
        ["", high] => format!("older than {high}"),
        [low, high] if low == high => low.to_owned(),
        [low, high] => {
            let low = if range.starts_with('[') {
                format!("{low} or newer")
            } else {
                format!("newer than {low}")
            };
            let high = if range.ends_with(']') {
                format!("{high} or older")
            } else {
                format!("older than {high}")
            };
            format!("{low} and {high}")
        }
        _ => range.to_owned(),
    }
}

/// Whether `a` is a newer version than `b`, for the versions of mod loaders.
pub fn is_newer(a: &str, b: &str) -> bool {
    maven_compare(a, b) == Ordering::Greater
}

/// The order Fabric Loader sees two versions in, for choosing between copies.
pub fn fabric_compare(a: &str, b: &str) -> Ordering {
    Fabric::parse(a).compare(&Fabric::parse(b))
}

// Fabric

#[derive(Debug, Clone)]
enum Fabric {
    Semantic(Semantic),
    /// Anything else can only be compared for being the same.
    Text(String),
}

#[derive(Debug, Clone)]
struct Semantic {
    numbers: Vec<u32>,
    prerelease: Option<String>,
}

impl Fabric {
    fn parse(text: &str) -> Self {
        Semantic::parse(text).map_or_else(|| Self::Text(text.to_owned()), Self::Semantic)
    }

    fn compare(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Semantic(a), Self::Semantic(b)) => a.compare(b),
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
            (Self::Semantic(_), Self::Text(_)) => Ordering::Greater,
            (Self::Text(_), Self::Semantic(_)) => Ordering::Less,
        }
    }
}

impl Semantic {
    fn parse(text: &str) -> Option<Self> {
        let text = text.split('+').next()?;
        let (numbers, prerelease) = match text.split_once('-') {
            Some((numbers, pre)) => (numbers, Some(pre)),
            None => (text, None),
        };
        let legal = |part: &str| {
            !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        };
        if prerelease.is_some_and(|p| !p.is_empty() && !p.split('.').all(legal)) {
            return None;
        }
        let number = |n: &str| n.parse::<u32>().ok().filter(|n| *n <= i32::MAX as u32);
        Some(Self {
            numbers: numbers.split('.').map(number).collect::<Option<_>>()?,
            prerelease: prerelease.map(str::to_owned),
        })
    }

    fn number(&self, at: usize) -> u32 {
        self.numbers.get(at).copied().unwrap_or(0)
    }

    fn compare(&self, other: &Self) -> Ordering {
        for i in 0..self.numbers.len().max(other.numbers.len()) {
            let order = self.number(i).cmp(&other.number(i));
            if order.is_ne() {
                return order;
            }
        }
        match (&self.prerelease, &other.prerelease) {
            (None, None) => Ordering::Equal,
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (Some(a), Some(b)) => compare_prerelease(a, b),
        }
    }
}

fn compare_prerelease(a: &str, b: &str) -> Ordering {
    let is_number = |s: &str| {
        s.bytes().all(|b| b.is_ascii_digit()) && !s.is_empty() && (s == "0" || !s.starts_with('0'))
    };
    let parts = |s: &str| -> Vec<String> {
        let parts = s.split('.').filter(|p| !p.is_empty());
        parts.map(str::to_owned).collect()
    };
    let (a, b) = (parts(a), parts(b));
    for (a, b) in a.iter().zip(&b) {
        let order = match (is_number(a), is_number(b)) {
            (true, true) => a.len().cmp(&b.len()).then_with(|| a.cmp(b)),
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => a.cmp(b),
        };
        if order.is_ne() {
            return order;
        }
    }
    a.len().cmp(&b.len())
}

/// Terms are separated by spaces and all of them have to match.
fn fabric_matches(predicate: &str, version: &Fabric) -> Option<bool> {
    let mut all = true;
    for term in predicate.split(' ').map(str::trim) {
        if !term.is_empty() && term != "*" {
            all &= fabric_term(term, version)?;
        }
    }
    Some(all)
}

fn fabric_term(term: &str, version: &Fabric) -> Option<bool> {
    let (operator, wanted) = [">=", "<=", ">", "<", "=", "~", "^"]
        .into_iter()
        .find_map(|op| Some((op, term.strip_prefix(op)?)))
        .unwrap_or(("=", term));

    if let Some(numbers) = wildcard(wanted) {
        if operator != "=" {
            return None;
        }
        let Fabric::Semantic(version) = version else {
            return Some(false);
        };
        return Some((0..numbers.len()).all(|i| version.number(i) == numbers[i]));
    }

    let wanted = Fabric::parse(wanted);
    let (Fabric::Semantic(version), Fabric::Semantic(wanted)) = (version, &wanted) else {
        let same = match (version, &wanted) {
            (Fabric::Text(a), Fabric::Text(b)) => a == b,
            _ => false,
        };
        return match (operator, &wanted) {
            (">" | "<", Fabric::Text(_)) => None,
            (">" | "<", _) => Some(false),
            _ => Some(same),
        };
    };
    let order = version.compare(wanted);
    let same_numbers = |count: usize| (0..count).all(|i| version.number(i) == wanted.number(i));
    Some(match operator {
        ">=" => order.is_ge(),
        "<=" => order.is_le(),
        ">" => order.is_gt(),
        "<" => order.is_lt(),
        "~" => order.is_ge() && same_numbers(2),
        "^" => order.is_ge() && same_numbers(1),
        _ => order.is_eq(),
    })
}

/// The fixed numbers of a version such as `1.21.x`.
fn wildcard(text: &str) -> Option<Vec<u32>> {
    let text = text.split('+').next()?;
    let parts: Vec<&str> = text.split('.').collect();
    let first = parts.iter().position(|p| matches!(*p, "x" | "X" | "*"))?;
    let rest_is_wild = parts[first..].iter().all(|p| matches!(*p, "x" | "X" | "*"));
    if first == 0 || !rest_is_wild {
        return None;
    }
    parts[..first].iter().map(|p| p.parse().ok()).collect()
}

// Maven

#[derive(Debug)]
enum Item {
    /// Digits without leading zeroes, so zero is empty.
    Number(String),
    Word(String),
    List(Vec<Item>),
}

const QUALIFIERS: [&str; 7] = ["alpha", "beta", "milestone", "rc", "snapshot", "", "sp"];
const RELEASE: &str = "5";

impl Item {
    fn number(digits: &str) -> Self {
        Self::Number(digits.trim_start_matches('0').to_owned())
    }

    fn word(text: &str, followed_by_digit: bool) -> Self {
        let text = match text {
            "a" if followed_by_digit => "alpha",
            "b" if followed_by_digit => "beta",
            "m" if followed_by_digit => "milestone",
            "ga" | "final" | "release" => "",
            "cr" => "rc",
            other => other,
        };
        Self::Word(text.to_owned())
    }

    fn is_null(&self) -> bool {
        match self {
            Self::Number(n) => n.is_empty(),
            Self::Word(w) => rank(w) == RELEASE,
            Self::List(l) => l.is_empty(),
        }
    }

    fn compare(&self, other: Option<&Self>) -> Ordering {
        use Ordering::{Equal, Greater, Less};
        match (self, other) {
            (Self::Number(n), None) => {
                if n.is_empty() {
                    Equal
                } else {
                    Greater
                }
            }
            (Self::Number(a), Some(Self::Number(b))) => a.len().cmp(&b.len()).then(a.cmp(b)),
            (Self::Number(_), Some(_)) => Greater,
            (Self::Word(w), None) => rank(w).as_str().cmp(RELEASE),
            (Self::Word(a), Some(Self::Word(b))) => rank(a).cmp(&rank(b)),
            (Self::Word(_), Some(_)) => Less,
            (Self::List(l), None) => {
                let mut orders = l.iter().map(|i| i.compare(None));
                orders.find(|o| o.is_ne()).unwrap_or(Equal)
            }
            (Self::List(_), Some(Self::Number(_))) => Less,
            (Self::List(_), Some(Self::Word(_))) => Greater,
            (Self::List(a), Some(Self::List(b))) => {
                for i in 0..a.len().max(b.len()) {
                    let order = match (a.get(i), b.get(i)) {
                        (Some(a), b) => a.compare(b),
                        (None, Some(b)) => b.compare(None).reverse(),
                        (None, None) => Equal,
                    };
                    if order.is_ne() {
                        return order;
                    }
                }
                Equal
            }
        }
    }
}

/// Known words sort before unknown ones, which sort by name.
fn rank(word: &str) -> String {
    match QUALIFIERS.iter().position(|q| *q == word) {
        Some(at) => at.to_string(),
        None => format!("{}-{word}", QUALIFIERS.len()),
    }
}

fn maven_compare(a: &str, b: &str) -> Ordering {
    maven_parse(a).compare(Some(&maven_parse(b)))
}

fn maven_parse(version: &str) -> Item {
    let version = version.to_lowercase();
    // Lists only ever nest at the end of another list, so they are collected
    // side by side here and folded together afterwards.
    let mut lists: Vec<Vec<Item>> = vec![Vec::new()];
    let mut is_digit = false;
    let mut start = 0;
    let item = |is_digit: bool, text: &str| {
        if is_digit {
            Item::number(text)
        } else {
            Item::word(text, false)
        }
    };
    let last = |lists: &mut Vec<Vec<Item>>, item: Item| {
        if let Some(list) = lists.last_mut() {
            list.push(item);
        }
    };
    for (i, c) in version.char_indices() {
        if c == '.' || c == '-' {
            let next = if i == start {
                Item::number("0")
            } else {
                item(is_digit, &version[start..i])
            };
            last(&mut lists, next);
            start = i + 1;
            if c == '-' {
                lists.push(Vec::new());
            }
        } else if c.is_ascii_digit() {
            if !is_digit && i > start {
                if lists.last().is_some_and(|l| !l.is_empty()) {
                    lists.push(Vec::new());
                }
                last(&mut lists, Item::word(&version[start..i], true));
                start = i;
                lists.push(Vec::new());
            }
            is_digit = true;
        } else {
            if is_digit && i > start {
                last(&mut lists, Item::number(&version[start..i]));
                start = i;
                lists.push(Vec::new());
            }
            is_digit = false;
        }
    }
    if version.len() > start {
        if !is_digit && lists.last().is_some_and(|l| !l.is_empty()) {
            lists.push(Vec::new());
        }
        last(&mut lists, item(is_digit, &version[start..]));
    }

    let mut inner: Option<Vec<Item>> = None;
    while let Some(mut list) = lists.pop() {
        list.extend(inner.take().map(Item::List));
        normalize(&mut list);
        inner = Some(list);
    }
    Item::List(inner.unwrap_or_default())
}

/// Drops trailing zeroes and empty parts, also those just before a nested list.
fn normalize(list: &mut Vec<Item>) {
    for i in (0..list.len()).rev() {
        if list[i].is_null() {
            list.remove(i);
        } else if !matches!(list[i], Item::List(_)) {
            break;
        }
    }
}

/// One or more ranges such as `[1.0,2.0)`, separated by commas. The version has
/// to be in one of them.
fn maven_contains(range: &str, version: &str) -> Option<bool> {
    let mut rest = range.trim();
    if !rest.starts_with(['[', '(']) {
        // "*", nothing, or a bare version, which Maven only sees as a preference.
        return Some(true);
    }
    let mut found = false;
    while !rest.is_empty() {
        let low_included = rest.starts_with('[');
        let body = rest.strip_prefix(['[', '('])?;
        let end = body.find([']', ')'])?;
        let high_included = body[end..].starts_with(']');
        let inner = &body[..end];
        found |= match inner.split_once(',') {
            None => maven_compare(version, inner.trim()).is_eq(),
            Some((low, high)) => {
                let (low, high) = (low.trim(), high.trim());
                let above = low.is_empty() || {
                    let order = maven_compare(version, low);
                    order.is_gt() || low_included && order.is_eq()
                };
                let below = high.is_empty() || {
                    let order = maven_compare(version, high);
                    order.is_lt() || high_included && order.is_eq()
                };
                above && below
            }
        };
        rest = body[end + 1..].trim_start();
        rest = rest.strip_prefix(',').unwrap_or(rest).trim_start();
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fabric(predicate: &str, version: &str) -> Option<bool> {
        Range::Fabric(vec![predicate.into()]).contains(version)
    }

    fn maven(range: &str, version: &str) -> Option<bool> {
        Range::Maven(range.into()).contains(version)
    }

    #[test]
    fn matches_like_fabric() {
        for (predicate, version, expected) in [
            ("*", "anything at all", true),
            (">=0.100.0", "0.116.7+1.21.1", true),
            (">=0.100.0", "0.99.9", false),
            (">=1.21", "1.21.1", true),
            ("~1.21", "1.21.11", true),
            ("~1.21", "1.22", false),
            ("~1.21.1", "1.21", false),
            ("^1.2.3", "1.9", true),
            ("^1.2.3", "2.0", false),
            ("1.21.x", "1.21", true),
            ("1.21.x", "1.21.8", true),
            ("1.21.x", "1.21.8-rc.1", true),
            ("1.21.x", "1.22", false),
            ("1.x", "1.99", true),
            (">=1.0 <2.0", "1.5", true),
            (">=1.0 <2.0", "2.0", false),
            ("<2.0", "2.0-beta.1", true),
            ("<2.0-", "2.0-beta.1", false),
            (">=2.0-", "2.0-beta.1", true),
            (">=2.0-beta.2", "2.0-beta.10", true),
            ("1.0", "1.0.0", true),
            ("=1.0+a", "1.0+b", true),
            ("mc1.21-3", "mc1.21-3", true),
            (">=mc1.21-3", "mc1.21-4", false),
            (">=1.0", "v1.0", false),
        ] {
            assert_eq!(
                fabric(predicate, version),
                Some(expected),
                "{predicate} {version}"
            );
        }
        assert_eq!(fabric(">=1.x", "1.2"), None);
        let either = Range::Fabric(vec!["1.20.1".into(), "1.21.1".into()]);
        assert_eq!(either.contains("1.21.1"), Some(true));
        assert_eq!(either.contains("1.21"), Some(false));
    }

    #[test]
    fn matches_like_maven() {
        for (range, version, expected) in [
            ("", "1", true),
            ("*", "1", true),
            ("1.0", "0.5", true),
            ("[1.0]", "1.0.0", true),
            ("[1.0]", "1.1", false),
            ("[21.1,)", "21.1.77", true),
            ("[21.1.80,)", "21.1.77", false),
            ("(,2.0)", "2.0-beta", true),
            ("[2.0,)", "2.0-beta", false),
            ("[1.21,1.21.1]", "1.21.1", true),
            ("[1.21,1.21.1)", "1.21.1", false),
            ("(1.0,2.0)", "1.0", false),
            ("[1.0,1.1],[2.0,)", "1.5", false),
            ("[1.0,1.1], [2.0,)", "2.5", true),
        ] {
            assert_eq!(maven(range, version), Some(expected), "{range} {version}");
        }
        assert_eq!(maven("[1.0", "1.0"), None);
    }

    /// Ordering taken from the tests of Maven itself.
    #[test]
    fn orders_like_maven() {
        let sorted = [
            "1-alpha2snapshot",
            "1-alpha2",
            "1-alpha-123",
            "1-beta-2",
            "1-beta123",
            "1-m2",
            "1-m11",
            "1-rc",
            "1-cr2",
            "1-rc123",
            "1-SNAPSHOT",
            "1",
            "1-sp",
            "1-sp2",
            "1-sp123",
            "1-abc",
            "1-def",
            "1-pom-1",
            "1-1-snapshot",
            "1-1",
            "1-2",
            "1-123",
        ];
        for (i, a) in sorted.iter().enumerate() {
            for b in &sorted[i + 1..] {
                assert_eq!(maven_compare(a, b), Ordering::Less, "{a} {b}");
                assert_eq!(maven_compare(b, a), Ordering::Greater, "{b} {a}");
            }
        }
        for (a, b) in [
            ("1", "1.0.0"),
            ("1ga", "1"),
            ("1x", "1.0.0-x"),
            ("1.0.0x", "1-x"),
            ("1a1", "1-alpha-1"),
            ("007", "7"),
        ] {
            assert_eq!(maven_compare(a, b), Ordering::Equal, "{a} {b}");
        }
        assert!(is_newer("21.1.200", "21.1.77"));
        assert!(is_newer("0.17.2", "0.16.14"));
        assert!(!is_newer("0.16.14", "0.16.14"));
    }

    #[test]
    fn describes_ranges_in_plain_words() {
        let fabric = |p: &str| Range::Fabric(vec![p.into()]).describe();
        assert_eq!(fabric(">=1.2-"), "1.2 or newer");
        assert_eq!(fabric("<1.2"), "older than 1.2");
        assert_eq!(fabric("*"), "");
        assert_eq!(fabric(">=1 <2"), "1 or newer and older than 2");
        assert_eq!(fabric(">=0.9.4- <=0.9.4"), "0.9.4");
        assert_eq!(fabric("~1.21"), "1.21.x");
        assert_eq!(fabric("~1.21.1"), "1.21.x, from 1.21.1");
        assert_eq!(fabric("^6.0"), "6.x");
        assert_eq!(fabric("0.9.x"), "0.9.x");
        let maven = |r: &str| Range::Maven(r.into()).describe();
        assert_eq!(maven("[1.2,)"), "1.2 or newer");
        assert_eq!(maven("(,1.2]"), "1.2 or older");
        assert_eq!(maven("[1.2]"), "1.2");
        assert_eq!(maven("[1,2)"), "1 or newer and older than 2");
        assert_eq!(maven("1.2"), "");
    }
}
