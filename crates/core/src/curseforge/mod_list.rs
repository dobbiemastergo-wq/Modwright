//! Reads `modlist.html`, the only place where a CurseForge pack names its mods.

use std::collections::HashSet;

use reqwest::Url;

use super::ManifestFile;

/// CurseForge's sections, with the folder their files belong in.
const SECTIONS: [(&str, &str); 4] = [
    ("mc-mods", "mods"),
    ("texture-packs", "resourcepacks"),
    ("shaders", "shaderpacks"),
    ("data-packs", "datapacks"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Nothing when the pack only has the project's number.
    pub name: Option<String>,
    pub author: Option<String>,
    pub place: Place,
}

/// Where a file comes from. Web addresses are built from this and never taken
/// from the pack as they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    CurseForge {
        section: Option<&'static str>,
        slug: Option<String>,
        project: Option<u64>,
        file: Option<u64>,
    },
    /// Written by Modwright for files it wasn't allowed to put in the pack.
    Modrinth { version: String },
}

pub struct Wanted {
    pub entries: Vec<Entry>,
    /// Files in the manifest that the list doesn't account for.
    pub unnamed: usize,
}

impl Entry {
    pub fn folder(&self) -> &'static str {
        let section = match &self.place {
            Place::CurseForge { section, .. } => section.unwrap_or(SECTIONS[0].0),
            Place::Modrinth { .. } => SECTIONS[0].0,
        };
        let known = SECTIONS.iter().find(|(name, _)| *name == section);
        known.map_or("mods", |(_, folder)| folder)
    }

    /// The page where a player can download it.
    pub fn page(&self) -> String {
        match &self.place {
            Place::CurseForge {
                section: Some(section),
                slug: Some(slug),
                ..
            } => format!("https://www.curseforge.com/minecraft/{section}/{slug}"),
            Place::CurseForge { project, .. } => {
                let project = project.unwrap_or_default();
                format!("https://www.curseforge.com/projects/{project}")
            }
            Place::Modrinth { version } => format!("https://modrinth.com/version/{version}"),
        }
    }
}

pub fn read(html: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    for link in html.split("<a ").skip(1) {
        let Some((tag, rest)) = link.split_once('>') else {
            continue;
        };
        let text = rest.split("</a>").next().unwrap_or_default();
        let Some(place) = address(tag).and_then(|a| read_place(&a)) else {
            continue;
        };
        let text = plain_text(text);
        let (name, author) = match text.strip_suffix(')').and_then(|t| t.rsplit_once("(by ")) {
            Some((name, author)) => (name.trim(), Some(author.trim().to_owned())),
            None => (text.as_str(), None),
        };
        entries.push(Entry {
            name: (!name.is_empty()).then(|| name.to_owned()),
            author,
            place,
        });
    }
    entries
}

fn address(tag: &str) -> Option<String> {
    let (_, value) = tag.split_once("href=")?;
    let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let value = value[1..].split(quote).next()?;
    Some(plain_text(value))
}

/// Without tags, and with `&amp;` and the like turned into what they stand for.
fn plain_text(html: &str) -> String {
    let mut text = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    for (code, c) in [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&#x27;", "'"),
        ("&apos;", "'"),
        ("&nbsp;", " "),
        ("&amp;", "&"),
    ] {
        text = text.replace(code, c);
    }
    text.trim().to_owned()
}

fn read_place(address: &str) -> Option<Place> {
    let url = Url::parse(address).ok()?;
    let host = url.host_str()?;
    let parts: Vec<&str> = url.path_segments()?.filter(|p| !p.is_empty()).collect();
    if host == "modrinth.com" {
        let version = parts.iter().skip_while(|p| **p != "version").nth(1)?;
        return is_slug(version).then(|| Place::Modrinth {
            version: (*version).to_owned(),
        });
    }
    if host != "curseforge.com" && !host.ends_with(".curseforge.com") {
        return None;
    }
    // `/minecraft/mc-mods/jei`, or in older packs `/mc-mods/238222` and `/projects/238222`.
    let at = parts
        .iter()
        .position(|p| *p == "projects" || SECTIONS.iter().any(|(name, _)| name == p))?;
    let section = SECTIONS.iter().map(|(name, _)| *name);
    let section = section.into_iter().find(|name| *name == parts[at]);
    let which = parts.get(at + 1).filter(|p| is_slug(p))?;
    let project = which.parse().ok();
    // Old addresses of projects had names in them too, which still are the names.
    let section = section.or(project.is_none().then_some(SECTIONS[0].0));
    Some(Place::CurseForge {
        section,
        slug: project.is_none().then(|| (*which).to_owned()),
        project,
        file: None,
    })
}

fn is_slug(text: &str) -> bool {
    let legal = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    !text.is_empty() && text.len() <= 128 && text.chars().all(legal)
}

/// Puts the list and the numbers in the manifest together. The two can be in a
/// different order, so they are only matched where the list has numbers as well.
pub fn combine(mut entries: Vec<Entry>, files: &[ManifestFile]) -> Wanted {
    let mut seen = HashSet::new();
    entries.retain(|e| seen.insert(e.page()));
    let mut listed = HashSet::new();
    let mut by_name = 0;
    for entry in &mut entries {
        match &mut entry.place {
            Place::CurseForge {
                project: Some(project),
                file,
                ..
            } => {
                listed.insert(*project);
                *file = files.iter().find(|f| f.project == *project).map(|f| f.file);
            }
            Place::CurseForge { .. } => by_name += 1,
            Place::Modrinth { .. } => {}
        }
    }
    let rest: Vec<&ManifestFile> = files
        .iter()
        .filter(|f| !listed.contains(&f.project))
        .collect();
    if by_name > 0 {
        return Wanted {
            unnamed: rest.len().saturating_sub(by_name),
            entries,
        };
    }
    entries.extend(rest.into_iter().map(|f| Entry {
        name: None,
        author: None,
        place: Place::CurseForge {
            section: None,
            slug: None,
            project: Some(f.project),
            file: Some(f.file),
        },
    }));
    Wanted {
        entries,
        unnamed: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(project: u64) -> ManifestFile {
        ManifestFile {
            project,
            file: project * 10,
            required: true,
        }
    }

    #[test]
    fn reads_links_from_new_and_old_packs() {
        let all = read(
            r#"<ul>
<li><a href="https://www.curseforge.com/minecraft/mc-mods/jei">Just Enough Items (JEI) (by mezz)</a></li>
<li><a href="https://minecraft.curseforge.com/mc-mods/220318">Biomes O&#39; Plenty (by Glitchfiend)</a></li>
<li><a href="https://www.curseforge.com/projects/32274">JourneyMap</a></li>
<li><a href='https://www.curseforge.com/minecraft/shaders/bsl-shaders'>BSL &amp; more (by CaptTatsu)</a></li>
<li><a href="https://modrinth.com/version/AbCd1234">Left out</a></li>
<li><a href="https://evil.example/minecraft/mc-mods/jei">Evil</a></li>
<li><a href="https://curseforge.com.evil.example/minecraft/mc-mods/jei">Evil</a></li>
<li><a href="javascript:alert(1)">Evil</a></li>
<li><a href="https://www.curseforge.com/minecraft/mc-mods/%2e%2e%2fx">Evil</a></li>
</ul>"#,
        );
        let short: Vec<_> = all
            .iter()
            .map(|e| (e.name.as_deref().unwrap(), e.author.as_deref(), e.page()))
            .collect();
        let site = "https://www.curseforge.com";
        assert_eq!(
            short,
            [
                (
                    "Just Enough Items (JEI)",
                    Some("mezz"),
                    format!("{site}/minecraft/mc-mods/jei")
                ),
                (
                    "Biomes O' Plenty",
                    Some("Glitchfiend"),
                    format!("{site}/projects/220318")
                ),
                ("JourneyMap", None, format!("{site}/projects/32274")),
                (
                    "BSL & more",
                    Some("CaptTatsu"),
                    format!("{site}/minecraft/shaders/bsl-shaders")
                ),
                (
                    "Left out",
                    None,
                    "https://modrinth.com/version/AbCd1234".into()
                ),
            ]
        );
        assert_eq!(all[3].folder(), "shaderpacks");
    }

    #[test]
    fn combines_the_list_with_the_manifest() {
        let numbers = read(r#"<a href="https://www.curseforge.com/projects/1">One</a>"#);
        let wanted = combine(numbers, &[file(2), file(1)]);
        let short: Vec<_> = wanted
            .entries
            .iter()
            .map(|e| match e.place {
                Place::CurseForge { file, .. } => (e.name.as_deref(), file),
                Place::Modrinth { .. } => unreachable!(),
            })
            .collect();
        assert_eq!(short, [(Some("One"), Some(10)), (None, Some(20))]);

        // With names only, there is no telling which file is which.
        let names = read(r#"<a href="https://www.curseforge.com/minecraft/mc-mods/one">One</a>"#);
        let wanted = combine(names, &[file(1), file(2), file(3)]);
        assert_eq!((wanted.entries.len(), wanted.unnamed), (1, 2));

        assert_eq!(combine(Vec::new(), &[file(1)]).entries.len(), 1);
    }
}
