//! Reads NBT, which is Minecraft's own data format.

const MAX_DEPTH: usize = 64;
const LIST: u8 = 9;
const COMPOUND: u8 = 10;

#[derive(Debug, Clone, PartialEq)]
pub enum Nbt {
    Number(i64),
    Text(String),
    List(Vec<Nbt>),
    Compound(Vec<(String, Nbt)>),
    /// Fractions and arrays, which nothing here needs.
    Other,
}

impl Nbt {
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

    pub fn is_true(&self, name: &str) -> bool {
        matches!(self.get(name), Some(Self::Number(n)) if *n != 0)
    }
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
            1..=4 => Nbt::Number(self.number(1 << (kind - 1))?),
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
