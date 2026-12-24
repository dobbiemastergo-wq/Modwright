//! Reads what a world says about itself in its `level.dat`: gzipped NBT, which
//! is Minecraft's own data format.

use std::{fs::File, io::Read, path::Path};

use flate2::read::GzDecoder;

/// Far more than a real `level.dat` has.
const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_DEPTH: usize = 64;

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
    let mut data = Vec::new();
    let unzipped = GzDecoder::new(File::open(file).ok()?);
    unzipped.take(MAX_BYTES).read_to_end(&mut data).ok()?;
    parse(&data)
}

fn parse(data: &[u8]) -> Option<Level> {
    let mut level = Level::default();
    let mut reader = Reader(data);
    let kind = reader.byte()?;
    reader.text()?;
    // The outermost thing is always a compound, without a useful name.
    (kind == COMPOUND).then_some(())?;
    reader.value(kind, "", 0, &mut level)?;
    Some(level)
}

const LIST: u8 = 9;
const COMPOUND: u8 = 10;

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn byte(&mut self) -> Option<u8> {
        Some(self.bytes(1)?[0])
    }

    /// A whole number of this many bytes, the largest part first.
    fn number(&mut self, size: usize) -> Option<i64> {
        let bytes = self.bytes(size)?;
        let first = i64::from(*bytes.first()? as i8);
        let rest = bytes[1..].iter();
        Some(rest.fold(first, |n, b| (n << 8) | i64::from(*b)))
    }

    fn text(&mut self) -> Option<String> {
        let length = self.bytes(2)?;
        let length = u16::from_be_bytes([length[0], length[1]]);
        let bytes = self.bytes(length.into())?;
        Some(String::from_utf8_lossy(bytes).into_owned())
    }

    /// Goes past one value, and keeps it if it is one of those in `Level`.
    fn value(&mut self, kind: u8, path: &str, depth: usize, level: &mut Level) -> Option<()> {
        if depth > MAX_DEPTH {
            return None;
        }
        match kind {
            1..=4 => {
                let number = self.number(1 << (kind - 1))?;
                match path {
                    "/Data/LastPlayed" => level.last_played = Some(number / 1000),
                    "/Data/GameType" => level.mode = Some(number),
                    // The second one is since Minecraft 26.1.
                    "/Data/hardcore" | "/Data/difficulty_settings/hardcore" => {
                        level.hardcore = number != 0
                    }
                    _ => {}
                }
            }
            5 => drop(self.bytes(4)?),
            6 => drop(self.bytes(8)?),
            8 => {
                let text = self.text()?;
                match path {
                    "/Data/LevelName" => level.name = Some(text),
                    "/Data/Version/Name" => level.minecraft = Some(text),
                    _ => {}
                }
            }
            LIST => {
                let kind = self.byte()?;
                for _ in 0..self.number(4)? {
                    // What is in a list has no name, so none of it can be wanted.
                    self.value(kind, "/", depth + 1, level)?;
                }
            }
            COMPOUND => loop {
                let kind = self.byte()?;
                if kind == 0 {
                    break;
                }
                let path = format!("{path}/{}", self.text()?);
                self.value(kind, &path, depth + 1, level)?;
            },
            7 | 11 | 12 => {
                let size = [1, 4, 8][usize::from(kind.saturating_sub(10))];
                let count = usize::try_from(self.number(4)?).ok()?;
                self.bytes(count.checked_mul(size)?)?;
            }
            _ => return None,
        }
        Some(())
    }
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
