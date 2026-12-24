//! Reads what a world says about itself in its `level.dat`: gzipped NBT, which
//! is Minecraft's own data format.

use std::{io::Read, path::Path};

use crate::nbt::{self, Nbt};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Level {
    pub name: Option<String>,
    /// Seconds since 1970.
    pub last_played: Option<i64>,
    /// 0 is survival, 1 creative, 2 adventure and 3 spectator.
    pub mode: Option<i64>,
    pub hardcore: bool,
    /// Such as `1.21.1`.
    pub minecraft: Option<String>,
}

/// Returns nothing if the file can't be read or understood.
pub fn read(file: &Path) -> Option<Level> {
    parse(&nbt::unzipped(file)?)
}

/// The same, for a file that isn't on the disk itself.
pub fn read_from(file: impl Read) -> Option<Level> {
    parse(&nbt::unzip(file)?)
}

fn parse(data: &[u8]) -> Option<Level> {
    let top = Nbt::parse(data).filter(|top| matches!(top, Nbt::Compound(_)))?;
    let Some(data) = top.get("Data") else {
        return Some(Level::default());
    };
    let new = data.get("difficulty_settings");
    Some(Level {
        name: data.text("LevelName").map(str::to_owned),
        last_played: data.number("LastPlayed").map(|time| time / 1000),
        mode: data.number("GameType"),
        // The second one is since Minecraft 26.1.
        hardcore: data.is_true("hardcore") || new.is_some_and(|d| d.is_true("hardcore")),
        minecraft: data
            .get("Version")
            .and_then(|v| v.text("Name"))
            .map(str::to_owned),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::{fs, io::Write};

    use flate2::{Compression, write::GzEncoder};

    use super::*;

    fn named(kind: u8, name: &str, value: &[u8]) -> Vec<u8> {
        let length = (name.len() as u16).to_be_bytes();
        [&[kind], &length[..], name.as_bytes(), value].concat()
    }

    fn text(value: &str) -> Vec<u8> {
        [&(value.len() as u16).to_be_bytes(), value.as_bytes()].concat()
    }

    /// The data of a survival world that was last played 1,000 seconds into 1970.
    fn data(name: &str) -> Vec<u8> {
        let version = [named(8, "Name", &text("1.21.1")), vec![0]].concat();
        let list_of_compounds = [
            &[10, 0, 0, 0, 2][..],
            &named(8, "Name", &text("no")),
            &[0, 0],
        ];
        let inside = [
            named(12, "Longs", &[&[0, 0, 0, 2][..], &[7; 16]].concat()),
            named(7, "Bytes", &[0, 0, 0, 3, 1, 2, 3]),
            named(11, "Ints", &[0, 0, 0, 1, 1, 2, 3, 4]),
            named(6, "BorderSize", &[1; 8]),
            named(9, "List", &list_of_compounds.concat()),
            named(9, "Empty", &[0, 0, 0, 0, 0]),
            named(10, "Version", &version),
            named(8, "LevelName", &text(name)),
            named(4, "LastPlayed", &1_000_000_i64.to_be_bytes()),
            named(3, "GameType", &0_i32.to_be_bytes()),
            named(1, "hardcore", &[0]),
            vec![0],
        ];
        named(
            10,
            "",
            &[named(10, "Data", &inside.concat()), vec![0]].concat(),
        )
    }

    pub fn write(file: &Path, name: &str) {
        let mut zip = GzEncoder::new(Vec::new(), Compression::fast());
        zip.write_all(&data(name)).unwrap();
        fs::write(file, zip.finish().unwrap()).unwrap();
    }

    #[test]
    fn reads_a_level() {
        let level = Level {
            name: Some("Mijn wereld é".into()),
            last_played: Some(1000),
            mode: Some(0),
            hardcore: false,
            minecraft: Some("1.21.1".into()),
        };
        assert_eq!(parse(&data("Mijn wereld é")), Some(level));
    }

    #[test]
    fn survives_damage() {
        let whole = data("World");
        for length in 0..whole.len() {
            assert_eq!(parse(&whole[..length]), None, "{length}");
        }
        // Lists in lists, without an end.
        let deep = [
            &named(10, "", b"")[..],
            &named(9, "x", b""),
            &[9, 0, 0, 0, 1].repeat(10_000),
        ];
        assert_eq!(parse(&deep.concat()), None);
    }
}
