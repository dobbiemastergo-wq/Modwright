//! Reads NBT, which is Minecraft's own data format.

use std::{fs::File, io::Read, path::Path};

use flate2::read::GzDecoder;

/// Far more than a real `level.dat` has.
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_DEPTH: usize = 64;
const LIST: u8 = 9;
const COMPOUND: u8 = 10;

#[derive(Debug, Clone, PartialEq)]
pub enum Nbt {
    /// Also how yes and no are written.
    Byte(i8),
    Number(i64),
    Text(String),
    List(Vec<Nbt>),
    Compound(Vec<(String, Nbt)>),
    /// Fractions and arrays, which nothing here needs.
    Other,
}

impl Nbt {
    /// Reads a gzipped file, such as a world's `level.dat`. Returns nothing if it
    /// isn't there or is damaged.
    pub fn read(file: &Path) -> Option<Self> {
        let mut data = Vec::new();
        let unzipped = GzDecoder::new(File::open(file).ok()?);
        unzipped.take(MAX_FILE_BYTES).read_to_end(&mut data).ok()?;
        Self::parse(&data)
    }

    /// Returns nothing if the data is damaged.
    pub fn parse(data: &[u8]) -> Option<Self> {
        let mut reader = Reader(data);
        let kind = reader.byte()?;
        reader.text()?;
        reader.value(kind, 0)
    }

    pub fn get(&self, name: &str) -> Option<&Self> {
        let Self::Compound(all) = self else {
            return None;
        };
        all.iter().find(|(n, _)| n == name).map(|(_, value)| value)
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        match self.get(name)? {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn number(&self, name: &str) -> Option<i64> {
        match self.get(name)? {
            Self::Byte(n) => Some((*n).into()),
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn is_true(&self, name: &str) -> bool {
        self.number(name).is_some_and(|n| n != 0)
    }
}

/// The things in a list at the top of a file, each also as it is in the file, so
/// that it can be put in another one. Returns nothing if there is no such list or
/// the data is damaged.
pub fn list_items<'a>(data: &'a [u8], name: &str) -> Option<Vec<(Nbt, &'a [u8])>> {
    let mut reader = Reader(data);
    if reader.byte()? != COMPOUND {
        return None;
    }
    reader.text()?;
    loop {
        let kind = reader.byte()?;
        if kind == 0 {
            return None;
        }
        if reader.text()? != name || kind != LIST {
            reader.value(kind, 1)?;
            continue;
        }
        let kind = reader.byte()?;
        let count = reader.number(4)?;
        let mut all = Vec::new();
        for _ in 0..count {
            let start = reader.0;
            let item = reader.value(kind, 2)?;
            all.push((item, &start[..start.len() - reader.0.len()]));
        }
        return Some(all);
    }
}

/// A file with nothing but a list of these compounds, from [`list_items`].
pub fn write_list(name: &str, compounds: &[&[u8]]) -> Vec<u8> {
    let mut data = vec![COMPOUND, 0, 0, LIST];
    data.extend((name.len() as u16).to_be_bytes());
    data.extend(name.as_bytes());
    data.push(COMPOUND);
    data.extend((compounds.len() as u32).to_be_bytes());
    data.extend(compounds.concat());
    data.push(0);
    data
}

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
        let (first, rest) = self.bytes(size)?.split_first()?;
        let first = i64::from(*first as i8);
        Some(rest.iter().fold(first, |n, b| (n << 8) | i64::from(*b)))
    }

    fn text(&mut self) -> Option<String> {
        let length = self.bytes(2)?;
        let length = u16::from_be_bytes([length[0], length[1]]);
        let bytes = self.bytes(length.into())?;
        Some(String::from_utf8_lossy(bytes).into_owned())
    }

    fn array(&mut self, size: usize) -> Option<Nbt> {
        let count = usize::try_from(self.number(4)?).ok()?;
        self.bytes(count.checked_mul(size)?)?;
        Some(Nbt::Other)
    }

    fn value(&mut self, kind: u8, depth: usize) -> Option<Nbt> {
        if depth > MAX_DEPTH {
            return None;
        }
        Some(match kind {
            1 => Nbt::Byte(self.byte()? as i8),
            2..=4 => Nbt::Number(self.number(1 << (kind - 1))?),
            5 => self.bytes(4).map(|_| Nbt::Other)?,
            6 => self.bytes(8).map(|_| Nbt::Other)?,
            7 => self.array(1)?,
            8 => Nbt::Text(self.text()?),
            LIST => {
                let kind = self.byte()?;
                let count = self.number(4)?;
                let mut all = Vec::new();
                for _ in 0..count {
                    all.push(self.value(kind, depth + 1)?);
                }
                Nbt::List(all)
            }
            COMPOUND => {
                let mut all = Vec::new();
                loop {
                    let kind = self.byte()?;
                    if kind == 0 {
                        break Nbt::Compound(all);
                    }
                    all.push((self.text()?, self.value(kind, depth + 1)?));
                }
            }
            11 => self.array(4)?,
            12 => self.array(8)?,
            _ => return None,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn named(kind: u8, name: &str, value: &[u8]) -> Vec<u8> {
        [&[kind][..], &text(name), value].concat()
    }

    pub fn text(value: &str) -> Vec<u8> {
        [&(value.len() as u16).to_be_bytes(), value.as_bytes()].concat()
    }

    fn sample() -> Vec<u8> {
        let inside = [
            named(12, "Longs", &[&[0, 0, 0, 2][..], &[7; 16]].concat()),
            named(7, "Bytes", &[0, 0, 0, 3, 1, 2, 3]),
            named(11, "Ints", &[0, 0, 0, 1, 1, 2, 3, 4]),
            named(6, "Double", &[1; 8]),
            named(5, "Float", &[1; 4]),
            named(9, "Empty", &[0; 5]),
            named(2, "Short", &(-2_i16).to_be_bytes()),
            named(1, "Yes", &[1]),
            named(1, "No", &[0]),
            named(8, "Name", &text("Café")),
            vec![0],
        ];
        named(10, "", &inside.concat())
    }

    #[test]
    fn reads_every_kind() {
        let data = Nbt::parse(&sample()).unwrap();
        assert_eq!(data.get("Short"), Some(&Nbt::Number(-2)));
        assert_eq!(data.get("Empty"), Some(&Nbt::List(Vec::new())));
        assert_eq!(data.text("Name"), Some("Café"));
        assert_eq!(data.text("Short"), None);
        assert!(data.is_true("Yes") && !data.is_true("No") && !data.is_true("Gone"));
    }

    #[test]
    fn puts_things_from_one_list_in_another() {
        let entry = |ip| [named(8, "ip", &text(ip)), named(5, "odd", &[1; 4]), vec![0]].concat();
        let (a, b) = (entry("a"), entry("b"));
        let data = write_list("servers", &[&a, &b]);
        let items = list_items(&data, "servers").unwrap();
        assert_eq!(items[1].0.text("ip"), Some("b"));
        assert_eq!((items[0].1, items[1].1), (&a[..], &b[..]));
        assert!(Nbt::parse(&data).is_some());
        assert!(list_items(&data, "other").is_none());
        for end in 0..data.len() - 1 {
            assert!(list_items(&data[..end], "servers").is_none(), "{end}");
        }
    }

    #[test]
    fn survives_damaged_data() {
        let whole = sample();
        for end in 0..whole.len() {
            assert_eq!(Nbt::parse(&whole[..end]), None, "{end}");
        }
        let deep = [&[9, 0, 0][..], &[9, 0, 0, 0, 1].repeat(1000)].concat();
        assert_eq!(Nbt::parse(&deep), None);
        // A list that says it has two billion things in it.
        assert_eq!(Nbt::parse(&[9, 0, 0, 1, 127, 255, 255, 255]), None);
    }
}
