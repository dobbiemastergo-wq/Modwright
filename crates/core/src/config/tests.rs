use super::*;

fn find<'a>(found: &'a Contents, name: &str) -> &'a ConfigSetting {
    let is = |s: &&ConfigSetting| s.name.join("/") == name;
    found
        .settings
        .iter()
        .find(is)
        .unwrap_or_else(|| panic!("no {name} in {found:#?}"))
}

/// Changes one setting, and makes sure that only that changed.
fn change(format: Format, text: &str, name: &str, to: ConfigValue) -> String {
    let before = format.read(text);
    let after = format.change(text, find(&before, name), &to).unwrap();
    let now = format.read(&after);
    assert_eq!(before.settings.len(), now.settings.len());
    for (old, new) in before.settings.iter().zip(&now.settings) {
        if new.name.join("/") == name {
            assert_eq!(new.value, to);
        } else {
            assert_eq!((&old.name, &old.value), (&new.name, &new.value));
        }
    }
    after
}

fn number(text: &str) -> ConfigValue {
    ConfigValue::Number(text.into())
}

fn text(text: &str) -> ConfigValue {
    ConfigValue::Text(text.into())
}

#[test]
fn reads_and_changes_json() {
    let file = "{\n  // How far you see\n  // Range: 2 ~ 32\n  \"distance\": 12,\n  quality: {\n    'clouds': true, // Costs a lot\n    \"name\": \"a \\\"b\\\" \\u00e9 \\ud83d\\ude00\",\n    \"off\": null,\n  },\n  \"list\": [1, 2, { \"in\": 0.5 }],\n}\n";
    let found = Format::Json.read(file);
    let names: Vec<_> = found.settings.iter().map(|s| s.name.join("/")).collect();
    assert_eq!(
        names,
        ["distance", "quality/clouds", "quality/name", "list/3/in"]
    );
    assert!(found.more);
    let distance = find(&found, "distance");
    assert_eq!(distance.value, number("12"));
    assert_eq!(distance.about, "How far you see");
    assert_eq!((distance.min, distance.max), (Some(2.0), Some(32.0)));
    assert_eq!(find(&found, "quality/clouds").about, "Costs a lot");
    assert_eq!(find(&found, "quality/name").value, text("a \"b\" é 😀"));

    let after = change(
        Format::Json,
        file,
        "quality/clouds",
        ConfigValue::Switch(false),
    );
    assert_eq!(after, file.replace("true", "false"));
    change(Format::Json, file, "quality/name", text("\\ \" \n é"));
    let much = Format::Json.change(file, distance, &number("33"));
    assert_eq!(
        much.unwrap_err().to_string(),
        "Choose a number from 2 to 32"
    );
    assert!(Format::Json.change(file, distance, &number("far")).is_err());
    let half = find(&found, "list/3/in");
    let after = Format::Json.change(file, half, &number("0,75")).unwrap();
    assert!(after.contains("\"in\": 0.75 }"));
    let after = Format::Json.change(file, half, &number("2")).unwrap();
    assert!(after.contains("\"in\": 2.0 }"));
}

#[test]
fn says_which_line_is_wrong() {
    assert_eq!(Format::Json.check("{\n\"a\": 1\n\"b\": 2\n}"), Some(3));
    assert_eq!(Format::Json.check("{ \"a\": tru }"), Some(1));
    assert_eq!(Format::Json.check("{ \"a\": 1"), Some(1));
    assert_eq!(Format::Json.check(""), Some(1));
    assert_eq!(Format::Json.check(&"[".repeat(100_000)), Some(1));
    assert_eq!(Format::Toml.check("a = 1\nb = \n"), Some(2));
    assert_eq!(Format::Toml.check("a = 1\n[b]\nc = \"d\"\n"), None);
    let broken = Format::Toml.read("a = 1\nb = \n");
    assert!(broken.settings.is_empty() && broken.more);
}

#[test]
fn reads_and_changes_toml() {
    let file = "#About all of it\n\n[client]\n\t#How fast\n\t# Default: 5\n\t#Range: > 0\n\tspeed = 5\n\t#Allowed Values: LOW, HIGH\n\tlevel = \"LOW\"\n\tscale = 1.0 # Size\n\tnames = [\"a]\", # b]\n\t\t'c']\n\tlong = \"\"\"\nx = 1\"\"\"\n\tday = 2026-01-01\n[client.\"more.things\"]\n\tpath = 'C:\\x'\n\ton = true\n[[rule]]\nid = 1\n[[rule]]\nid = 2\n[rule.sub]\nid = 3\n";
    let found = Format::Toml.read(file);
    let names: Vec<_> = found.settings.iter().map(|s| s.name.join("/")).collect();
    assert_eq!(
        names,
        [
            "client/speed",
            "client/level",
            "client/scale",
            "client/more.things/path",
            "client/more.things/on",
            "rule/1/id",
            "rule/2/id",
            "rule/2/sub/id",
        ]
    );
    assert!(found.more);
    let speed = find(&found, "client/speed");
    assert_eq!(speed.about, "How fast");
    assert_eq!(speed.default.as_deref(), Some("5"));
    assert_eq!((speed.min, speed.max), (Some(0.0), None));
    let level = find(&found, "client/level");
    assert_eq!(level.options, ["LOW", "HIGH"]);
    assert_eq!(find(&found, "client/scale").about, "Size");

    let after = change(Format::Toml, file, "client/level", text("HIGH"));
    assert_eq!(after, file.replace("\"LOW\"", "\"HIGH\""));
    change(Format::Toml, file, "client/scale", number("2.0"));
    change(
        Format::Toml,
        file,
        "client/more.things/path",
        text("D:\\new"),
    );
    change(Format::Toml, file, "rule/2/id", number("7"));
    assert!(Format::Toml.change(file, level, &text("MAX")).is_err());
    assert!(Format::Toml.change(file, speed, &number("1.5")).is_err());
    assert!(
        Format::Toml
            .change(file, speed, &ConfigValue::Switch(true))
            .is_err()
    );
}

#[test]
fn reads_and_changes_properties() {
    let file = "#Written by the mod\r\n#Mon Jan 01\r\n\r\n# Shaders on\r\nenable=true\r\npack = BSL v10\\: new\r\nempty=\r\nlong=a\\\r\n  b\r\nsize:5\r\n";
    let found = Format::Properties.read(file);
    let names: Vec<_> = found.settings.iter().map(|s| s.name.join("/")).collect();
    assert_eq!(names, ["enable", "pack", "empty", "size"]);
    assert_eq!(find(&found, "enable").about, "Shaders on");
    assert_eq!(find(&found, "pack").value, text("BSL v10: new"));
    assert!(found.more);

    let after = change(Format::Properties, file, "empty", text("C:\\é"));
    assert!(after.contains("empty=C:\\\\\\u00e9\r\n"), "{after}");
    let after = change(
        Format::Properties,
        file,
        "enable",
        ConfigValue::Switch(false),
    );
    assert_eq!(after, file.replace("true", "false"));
}

#[test]
fn reads_and_changes_forges_old_files() {
    let file = "# Configuration file\n\n~CONFIG_VERSION: 1\n\n##########\n# general\n##########\n\ngeneral {\n    # Drops things [default: true]\n    B:drops=true\n    # How many [range: 1 ~ 64, default: 16]\n    I:\"stack size\"=16\n    S:words <\n        a=b\n     >\n    inner {\n        S:name=\n    }\n}\nplain=5\n";
    let found = Format::Cfg.read(file);
    let names: Vec<_> = found.settings.iter().map(|s| s.name.join("/")).collect();
    assert_eq!(
        names,
        [
            "general/drops",
            "general/stack size",
            "general/inner/name",
            "plain"
        ]
    );
    let size = find(&found, "general/stack size");
    assert_eq!(size.about, "How many");
    assert_eq!(size.default.as_deref(), Some("16"));
    assert_eq!(size.max, Some(64.0));
    assert_eq!(find(&found, "general/drops").about, "Drops things");
    let after = change(Format::Cfg, file, "general/inner/name", text("x"));
    assert_eq!(after, file.replace("S:name=", "S:name=x"));
    assert!(Format::Cfg.change(file, size, &number("65")).is_err());
}

#[test]
fn the_last_one_counts() {
    let found = Format::Json.read(r#"{ "a": 1, "a": 2 }"#);
    assert_eq!(found.settings.len(), 1);
    assert_eq!(found.settings[0].value, number("2"));
}
