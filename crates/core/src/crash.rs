//! Makes sense of Minecraft's log and crash reports.

use std::collections::HashSet;

#[derive(Debug, PartialEq, Eq)]
pub enum Ending {
    /// It got to the main menu.
    Started,
    Crashed,
    /// It stopped, or is still loading, without saying anything useful.
    Unclear,
}

/// What a log says about how the game went.
pub fn ending(log: &str) -> Ending {
    const CRASHED: [&str; 10] = [
        "Crash report saved to",
        "crash report has been saved to",
        "Incompatible mods found!",
        "Some of your mods are incompatible with the game or each other",
        "Missing or unsupported mandatory dependencies",
        "Could not execute entrypoint stage",
        "Failed to start Minecraft",
        "Exception in thread \"main\"",
        "Mod loading has failed",
        "Failed to complete lifecycle event",
    ];
    if CRASHED.iter().any(|text| log.contains(text)) {
        Ending::Crashed
    } else if reached_menu(log) {
        Ending::Started
    } else {
        Ending::Unclear
    }
}

/// The sound engine starts at the end of loading, just before the main menu.
pub fn reached_menu(log: &str) -> bool {
    log.contains("Sound engine started")
}

/// A mod that a crash points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Clue {
    Id(String),
    /// Such as `sodium-0.6.jar`.
    File(String),
    /// Such as `com/example/Thing.class`.
    Class(String),
}

/// The part of a crash report that says what went wrong, without the long list
/// of details about the PC.
pub fn core_of(report: &str) -> &str {
    let start = report.find("Description:").unwrap_or(0);
    let rest = &report[start..];
    let end = rest.find("A detailed walkthrough of the error");
    &rest[..end.unwrap_or(rest.len())]
}

/// The clues in a crash, the strongest first: mods that are blamed by name, then
/// the code that was running, starting with the deepest cause.
pub fn clues(text: &str) -> Vec<Clue> {
    let mut clues = Vec::new();
    for line in text.lines() {
        for (before, after) in [
            ("provided by '", '\''),
            ("Mixin apply for mod ", ' '),
            ("Failure message: ", '\n'),
            ("Mod file: ", '\n'),
            ("Mod File: ", '\n'),
            ("-- Mod loading issue for: ", ' '),
            ("-- MOD ", ' '),
            (" from mod ", ' '),
        ] {
            let Some((_, rest)) = line.split_once(before) else {
                continue;
            };
            let found = rest.split(after).next().unwrap_or_default().trim();
            if before.contains("ile: ") {
                let name = found.rsplit(['/', '\\']).next().unwrap_or_default();
                clues.push(Clue::File(name.to_owned()));
            } else if before.starts_with("Failure") {
                // "Some Mod (somemod) has failed to load correctly"
                let id = found.split_once(") has failed").map(|(name, _)| name);
                let id = id.and_then(|name| name.rsplit_once('('));
                clues.extend(id.map(|(_, id)| Clue::Id(id.to_owned())));
            } else {
                let id = found.trim_matches(|c: char| !c.is_ascii_alphanumeric());
                clues.push(Clue::Id(id.to_owned()));
            }
        }
    }

    let mut causes: Vec<Vec<&str>> = vec![Vec::new()];
    for line in text.lines().map(str::trim) {
        if line.starts_with("Caused by:") {
            causes.push(Vec::new());
        }
        if let (Some(frame), Some(cause)) = (line.strip_prefix("at "), causes.last_mut()) {
            cause.push(frame);
        }
    }
    for frame in causes.iter().rev().flatten() {
        clues.extend(clues_in_frame(frame));
    }
    let mut unique = Vec::new();
    for clue in clues {
        if !unique.contains(&clue) {
            unique.push(clue);
        }
    }
    unique
}

/// Reads a line such as
/// `TRANSFORMER/jei@19.21.0/mezz.jei.Internal.start(Internal.java:20)` or
/// `knot//net.minecraft.class_310.handler$zab000$sodium$init(class_310.java:512)`.
fn clues_in_frame(frame: &str) -> Vec<Clue> {
    const NOT_MODS: [&str; 14] = [
        "java.",
        "javax.",
        "jdk.",
        "sun.",
        "com.sun.",
        "net.minecraft.",
        "com.mojang.",
        "net.fabricmc.loader.",
        "net.neoforged.",
        "net.minecraftforge.",
        "cpw.mods.",
        "org.spongepowered.",
        "org.lwjgl.",
        "com.google.",
    ];
    let mut clues = Vec::new();
    // Lambdas have a slash in their name, which would confuse the next step.
    let call = frame.split("$$Lambda").next().unwrap_or_default();
    let call = call.split('(').next().unwrap_or_default();
    if let Some((module, _)) = call.split_once('@') {
        let id = module.rsplit('/').next().unwrap_or_default();
        clues.push(Clue::Id(id.to_owned()));
    }
    let name = call.rsplit('/').next().unwrap_or_default();
    let (class, method) = match frame.contains("$$Lambda") {
        true => (name, ""),
        false => name.rsplit_once('.').unwrap_or((name, "")),
    };
    // Code that a mod puts into another class is named like `handler$abc000$modid$name`.
    let mut parts = method.split('$');
    if parts.next().is_some_and(|kind| !kind.is_empty()) && method.matches('$').count() >= 3 {
        clues.extend(parts.nth(1).map(|id| Clue::Id(id.to_owned())));
    }
    if class.contains('.') && !NOT_MODS.iter().any(|p| class.starts_with(p)) {
        clues.push(Clue::Class(format!("{}.class", class.replace('.', "/"))));
    }
    clues
}

pub fn classes(clues: &[Clue]) -> HashSet<String> {
    let class = |clue: &Clue| match clue {
        Clue::Class(name) => Some(name.clone()),
        _ => None,
    };
    clues.iter().filter_map(class).collect()
}

/// One or a few lines that say what went wrong, for people who can read them.
pub fn summary(text: &str) -> String {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    if text.starts_with("Description:") {
        return lines.take(2).collect::<Vec<_>>().join("\n");
    }
    // Fabric lists what to do about mods that don't fit together.
    if let Some(at) = lines
        .clone()
        .position(|l| l.contains("Incompatible mods found!") || l.contains("Some of your mods are"))
    {
        let list = lines.skip(at + 1).skip_while(|l| !l.starts_with('-'));
        let list = list.take_while(|l| l.starts_with('-')).take(6);
        return list.collect::<Vec<_>>().join("\n");
    }
    let error = lines.find(|l| {
        l.contains("Exception") || l.contains("Could not execute") || l.contains("Error:")
    });
    error.unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> Clue {
        Clue::Id(text.into())
    }

    #[test]
    fn reads_a_fabric_crash_report() {
        let report = "---- Minecraft Crash Report ----\n// Oops.\n\nTime: 2026-12-23\n\
            Description: Rendering overlay\n\n\
            java.lang.RuntimeException: Could not execute entrypoint stage 'client' due to errors, provided by 'shiny' at 'com.shiny.Main'!\n\
            \tat net.fabricmc.loader.impl.FabricLoaderImpl.lambda$x$2(FabricLoaderImpl.java:409)\n\
            Caused by: java.lang.NoSuchMethodError: nope\n\
            \tat knot//com.library.Tools.make(Tools.java:20)\n\
            \tat knot//net.minecraft.class_310.handler$zab000$other-mod$init(class_310.java:512)\n\
            \tat knot//com.shiny.Main$$Lambda/0x00007f.run(Unknown Source)\n\n\
            A detailed walkthrough of the error, its code path and all known details is as follows:\n\
            \tat com.unrelated.Thing.go(Thing.java:1)\n";
        let core = core_of(report);
        assert_eq!(
            clues(core),
            [
                id("shiny"),
                Clue::Class("com/library/Tools.class".into()),
                id("other-mod"),
                Clue::Class("com/shiny/Main.class".into()),
            ]
        );
        assert!(summary(core).starts_with("Description: Rendering overlay\njava.lang.Runtime"));
    }

    #[test]
    fn reads_a_neoforge_crash_report() {
        let report = "Description: Mod loading failures have occurred\n\
            -- Mod loading issue for: brokenmod --\n\
            Mod file: C:\\packs\\mods\\brokenmod-1.0.jar\n\
            Failure message: Broken Mod (Beta) (brokenmod) has failed to load correctly\n\
            \tat TRANSFORMER/brokenmod@1.0/org.broken.Mod.<init>(Mod.java:3) ~[brokenmod-1.0.jar:1.0] {re:classloading}\n";
        assert_eq!(
            clues(report),
            [
                id("brokenmod"),
                Clue::File("brokenmod-1.0.jar".into()),
                Clue::Class("org/broken/Mod.class".into()),
            ]
        );
    }

    #[test]
    fn reads_what_fabric_says_about_mods_that_do_not_fit() {
        let log = "[12:00:00] [main/ERROR]: Incompatible mods found!\n\
            net.fabricmc.loader.impl.FormattedException: Some of your mods are incompatible with the game or each other!\n\
            A potential solution has been determined, this may resolve your problem:\n\
            \t - Install fabric-api, version 0.100 or later.\n\
            More details:\n\
            \t - Mod 'Shiny' (shiny) 1.0 requires version 0.100 or later of fabric-api, which is missing!\n";
        assert_eq!(ending(log), Ending::Crashed);
        assert_eq!(
            summary(log),
            "- Install fabric-api, version 0.100 or later."
        );
    }

    #[test]
    fn tells_how_a_game_ended() {
        assert_eq!(
            ending("[Render thread/INFO]: Sound engine started\nStopping!"),
            Ending::Started
        );
        assert_eq!(ending("Loading 80 mods"), Ending::Unclear);
        let crash = "Sound engine started\n#@!@# Game crashed! Crash report saved to: #@!@# x";
        assert_eq!(ending(crash), Ending::Crashed);
    }
}
