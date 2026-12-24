//! Writes CurseForge pack files. Without a key from CurseForge there is no way to
//! find a mod's number there, so mods go in as files. That is only allowed for
//! mods whose licence lets others share them. The rest is listed by name.

use std::{collections::HashSet, path::Path};

use super::{MANIFEST, MANIFEST_TYPE, MOD_LIST, Manifest, ManifestFile, Minecraft, ModLoader};
use crate::{
    Api, Loader, Pack, Result,
    content::{CONTENT, hash_content, recognise},
    extras,
    kind::OFF,
    mrpack::write_zip,
    store::Missing,
};

/// Licences, by the start of their SPDX name, that let anyone pass a file on.
const SHAREABLE: [&str; 17] = [
    "0BSD",
    "AFL-",
    "AGPL-",
    "Apache-",
    "Artistic-",
    "BSD-",
    "BSL-1",
    "CC-BY-",
    "CC0-",
    "EPL-",
    "EUPL-",
    "GPL-",
    "ISC",
    "LGPL-",
    "MIT",
    "MPL-",
    "Zlib",
];
const ALSO_SHAREABLE: [&str; 2] = ["Unlicense", "WTFPL"];

/// Returns the names of files that couldn't be put in.
pub async fn export(
    api: &Api,
    pack: &Pack,
    missing: &[Missing],
    game: &Path,
    extras: &[String],
    to: &Path,
) -> Result<Vec<String>> {
    let hashed = hash_content(game)?;
    let known = recognise(api, &hashed).await?;
    let ids: Vec<String> = known.iter().map(|(_, v)| v.project_id.clone()).collect();
    let projects = api.projects(&ids).await?;

    let (mut list, mut left_out) = (String::new(), Vec::new());
    let mut allowed = HashSet::new();
    let mut item = |page: &str, name: &str| {
        let (page, name) = (escape(page), escape(name));
        list.push_str(&format!("<li><a href=\"{page}\">{name}</a></li>\n"));
    };
    for (path, _) in &hashed {
        // The pack works the same without a file that is off, so that isn't worth
        // telling. In the list it would be downloaded again as one that is on.
        let is_on = !path.ends_with(OFF);
        let Some((file, version)) = known.iter().find(|(f, _)| f.path == *path) else {
            let listed = pack.files.iter().find(|f| f.path == *path);
            if is_on {
                left_out.push(listed.map_or(path.clone(), |f| f.title.clone()));
            }
            continue;
        };
        let licence = projects.get(&version.project_id);
        let licence = licence.and_then(|p| p.license.as_ref());
        if licence.is_some_and(|l| may_share(&l.id)) {
            allowed.insert(path.to_lowercase());
        } else if is_on {
            left_out.push(file.title.clone());
        }
        // Packyard reads this again when it imports the pack.
        if is_on {
            item(
                &format!("https://modrinth.com/version/{}", version.id),
                &file.title,
            );
        }
    }
    let mut files = Vec::new();
    for m in missing {
        item(&m.page, m.name.as_deref().unwrap_or(&m.page));
        match (m.project, m.file) {
            (Some(project), Some(file)) => files.push(ManifestFile {
                project,
                file,
                required: true,
            }),
            _ => left_out.push(m.name.clone().unwrap_or_else(|| m.page.clone())),
        }
    }

    let manifest = Manifest {
        minecraft: Minecraft {
            version: pack.minecraft.clone(),
            mod_loaders: loader_id(pack)
                .map(|id| ModLoader { id, primary: true })
                .into_iter()
                .collect(),
        },
        manifest_type: MANIFEST_TYPE.into(),
        manifest_version: 1,
        name: pack.name.clone(),
        version: pack.version.clone(),
        author: String::new(),
        files,
        overrides: super::overrides(),
    };
    let texts = [
        (MANIFEST.to_owned(), serde_json::to_vec_pretty(&manifest)?),
        (
            MOD_LIST.to_owned(),
            format!("<ul>\n{list}</ul>\n").into_bytes(),
        ),
    ];
    // Extra folders such as global_packs hold other people's packs too. Nobody
    // looked up whether those may be shared.
    let packed = extras::packed_files(game, extras)?;
    left_out.extend(
        packed
            .iter()
            .map(|path| path.to_string_lossy().replace('\\', "/")),
    );
    let keep = |path: &Path| may_go_in(path, &allowed) && !packed.contains(path);
    write_zip(&texts, "overrides/", game, extras, keep, to)?;
    left_out.sort_by_key(|name| name.to_lowercase());
    Ok(left_out)
}

/// Settings always may. Mods and other packs have to be allowed, wherever in
/// their folder they are, and also when they are switched off.
fn may_go_in(path: &Path, allowed: &HashSet<String>) -> bool {
    let path = path.to_string_lossy().replace('\\', "/").to_lowercase();
    let content = CONTENT
        .iter()
        .any(|(folder, _)| path.split('/').next() == Some(folder));
    let bare = path.strip_suffix(OFF).unwrap_or(&path);
    let packed = bare.ends_with(".jar") || bare.ends_with(".zip");
    allowed.contains(&path) || !(content && packed)
}

fn may_share(licence: &str) -> bool {
    // These forbid changed copies or money, and some packs earn money.
    let limited = licence.contains("-NC") || licence.contains("-ND");
    !limited
        && (SHAREABLE.iter().any(|s| licence.starts_with(s)) || ALSO_SHAREABLE.contains(&licence))
}

/// Nothing for a pack without a mod loader.
fn loader_id(pack: &Pack) -> Option<String> {
    if pack.loader == Loader::Vanilla {
        return None;
    }
    let name = pack.loader.name().to_lowercase();
    // The first NeoForge still counted along with Forge.
    let between = match pack.loader {
        Loader::NeoForge if pack.minecraft == "1.20.1" => "-1.20.1",
        _ => "",
    };
    Some(format!("{name}{between}-{}", pack.loader_version))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_shares_what_the_licence_allows() {
        for yes in [
            "MIT",
            "LGPL-3.0-only",
            "Apache-2.0",
            "CC-BY-SA-4.0",
            "CC0-1.0",
            "Unlicense",
        ] {
            assert!(may_share(yes), "{yes}");
        }
        for no in [
            "LicenseRef-All-Rights-Reserved",
            "LicenseRef-Custom",
            "CC-BY-NC-4.0",
            "CC-BY-ND-4.0",
            "",
        ] {
            assert!(!may_share(no), "{no}");
        }
        let allowed = HashSet::from(["mods/a.jar".to_owned()]);
        let may = |path: &str| may_go_in(Path::new(path), &allowed);
        assert!(may("mods/A.jar") && may("mods/a.txt") && may("config/x.zip"));
        assert!(!may("mods/b.jar") && !may("mods/b.jar.disabled") && !may("mods/1.20/a.jar"));
    }
}
