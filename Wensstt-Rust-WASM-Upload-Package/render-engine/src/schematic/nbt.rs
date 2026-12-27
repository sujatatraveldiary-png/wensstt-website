//! Minimal reader for Minecraft's NBT format (the format .litematic files are saved in).
//! A port of `Nbt.java`: compounds keep their key order, lists and arrays become `Vec`s.

use std::io::{self, BufReader, Read};

use flate2::read::MultiGzDecoder;

/// One NBT value. Every value is kept, even the kinds the renderer never reads (byte arrays).
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<i8>),
    String(String),
    List(Vec<Tag>),
    Compound(Compound),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

/// A compound tag. Keys stay in file order, like the `LinkedHashMap` the Java reader used, because the
/// order of regions decides which region wins where they overlap.
#[derive(Debug, Clone, Default)]
pub struct Compound(Vec<(String, Tag)>);

/// Why a file could not be read as NBT.
#[derive(Debug)]
pub enum NbtError {
    /// Not gzip, cut short, or damaged compressed data: the file isn't a schematic at all.
    Invalid(String),
    /// Readable, but the NBT inside is wrong (the message says how).
    Corrupt(String),
}

impl std::fmt::Display for NbtError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NbtError::Invalid(m) | NbtError::Corrupt(m) => f.write_str(m),
        }
    }
}

impl From<io::Error> for NbtError {
    fn from(e: io::Error) -> Self {
        NbtError::Invalid(e.to_string())
    }
}

impl Compound {
    pub const EMPTY: Compound = Compound(Vec::new());

    pub fn get(&self, key: &str) -> Option<&Tag> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Tag)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Adds a key; a repeated key replaces the old value in its old place, as `LinkedHashMap.put` does.
    pub fn put(&mut self, key: String, value: Tag) {
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => self.0.push((key, value)),
        }
    }

    /// The compound under `key`, or an empty one.
    pub fn compound(&self, key: &str) -> &Compound {
        static EMPTY: Compound = Compound::EMPTY;
        match self.get(key) {
            Some(Tag::Compound(c)) => c,
            _ => &EMPTY,
        }
    }

    /// The list under `key`, or an empty one.
    pub fn list(&self, key: &str) -> &[Tag] {
        match self.get(key) {
            Some(Tag::List(l)) => l,
            _ => &[],
        }
    }

    /// Any number under `key` converted like Java's `Number.intValue()`, or `def`.
    pub fn get_int(&self, key: &str, def: i32) -> i32 {
        self.get(key).and_then(Tag::as_i32).unwrap_or(def)
    }

    pub fn get_string<'a>(&'a self, key: &str, def: &'a str) -> &'a str {
        match self.get(key) {
            Some(Tag::String(s)) => s,
            _ => def,
        }
    }
}

impl Tag {
    /// Java's `Number.intValue()`: longs wrap, floats truncate and saturate (NaN is 0).
    pub fn as_i32(&self) -> Option<i32> {
        Some(match *self {
            Tag::Byte(v) => v as i32,
            Tag::Short(v) => v as i32,
            Tag::Int(v) => v,
            Tag::Long(v) => v as i32,
            Tag::Float(v) => v as i32,
            Tag::Double(v) => v as i32,
            _ => return None,
        })
    }

    /// Java's `String.valueOf` for the values block properties can hold.
    pub fn to_java_string(&self) -> String {
        match self {
            Tag::Byte(v) => v.to_string(),
            Tag::Short(v) => v.to_string(),
            Tag::Int(v) => v.to_string(),
            Tag::Long(v) => v.to_string(),
            Tag::Float(v) => java_float(v.to_string(), v.fract() == 0.0 && v.abs() < 1e7),
            Tag::Double(v) => java_float(v.to_string(), v.fract() == 0.0 && v.abs() < 1e7),
            Tag::String(s) => s.clone(),
            // never seen in block properties; Java would print an array or map address here
            other => format!("{other:?}"),
        }
    }
}

/// Close enough to Java's float printing for the whole numbers properties use ("1.0", not "1").
fn java_float(shortest: String, whole: bool) -> String {
    if whole { shortest + ".0" } else { shortest }
}

/// Reads a gzip-compressed NBT file and returns its root compound.
pub fn read_compressed(input: impl Read) -> Result<Compound, NbtError> {
    let mut r = Reader { inner: BufReader::with_capacity(1 << 16, MultiGzDecoder::new(input)) };
    let ty = r.u8()?;
    if ty != 10 {
        return Err(NbtError::Corrupt("Not an NBT file (root tag is not a compound)".into()));
    }
    r.utf()?; // root name, usually empty
    r.compound(0, Place::Root)
}

/// Where in a `.litematic` file a tag sits, so parts nothing reads can be skipped without building them.
/// Containers full of items can make `TileEntities` tens of megabytes of tiny tags.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Root,
    Regions,
    Region,
    TileEntityList,
    TileEntity,
    Other,
}

impl Place {
    fn child(self, key: &str) -> Place {
        match (self, key) {
            (Place::Root, "Regions") => Place::Regions,
            (Place::Regions, _) => Place::Region,
            (Place::Region, "TileEntities") => Place::TileEntityList,
            _ => Place::Other,
        }
    }

    fn element(self) -> Place {
        if self == Place::TileEntityList { Place::TileEntity } else { Place::Other }
    }

    /// Entities, scheduled ticks and container contents never affect the picture or the material list.
    fn skips(self, key: &str) -> bool {
        match self {
            Place::Region => matches!(key, "Entities" | "PendingBlockTicks" | "PendingFluidTicks"),
            Place::TileEntity => key == "Items",
            _ => false,
        }
    }
}

struct Reader<R: Read> {
    inner: R,
}

impl<R: Read> Reader<R> {
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N], NbtError> {
        let mut b = [0u8; N];
        self.inner.read_exact(&mut b)?;
        Ok(b)
    }

    fn u8(&mut self) -> Result<u8, NbtError> {
        Ok(self.bytes::<1>()?[0])
    }

    fn i32(&mut self) -> Result<i32, NbtError> {
        Ok(i32::from_be_bytes(self.bytes()?))
    }

    /// Reads `length` big-endian values of `N` bytes. Memory grows with the data actually read, so a
    /// damaged length can't reserve gigabytes up front.
    fn array<const N: usize, T>(&mut self, length: usize, conv: fn([u8; N]) -> T) -> Result<Vec<T>, NbtError> {
        let mut out = Vec::with_capacity(length.min(1 << 16));
        let mut buf = vec![0u8; N * length.min(1 << 14)];
        let mut left = length;
        while left > 0 {
            let n = left.min(1 << 14);
            let chunk = &mut buf[..n * N];
            self.inner.read_exact(chunk)?;
            out.extend(chunk.chunks_exact(N).map(|c| conv(c.try_into().unwrap())));
            left -= n;
        }
        Ok(out)
    }

    /// Java's `DataInputStream.readUTF`: a u16 length, then "modified UTF-8".
    fn utf(&mut self) -> Result<String, NbtError> {
        let len = u16::from_be_bytes(self.bytes()?) as usize;
        let mut b = vec![0u8; len];
        self.inner.read_exact(&mut b)?;
        if b.iter().all(|&c| c != 0 && c < 0x80) {
            return Ok(String::from_utf8(b).unwrap());
        }
        decode_modified_utf8(&b).ok_or_else(|| NbtError::Corrupt("Corrupt NBT (malformed text)".into()))
    }

    fn length(&mut self) -> Result<usize, NbtError> {
        let length = self.i32()?;
        if !(0..=64_000_000).contains(&length) {
            return Err(NbtError::Corrupt(format!("Corrupt NBT (bad array length {length})")));
        }
        Ok(length as usize)
    }

    /// Reads past a tag without keeping it, with the same checks as reading it.
    fn skip(&mut self, ty: u8, depth: u32) -> Result<(), NbtError> {
        if depth > 512 {
            return Err(NbtError::Corrupt("NBT nested too deeply".into()));
        }
        let fixed = |n: usize, r: &mut Self| -> Result<(), NbtError> {
            let copied = io::copy(&mut (&mut r.inner).take(n as u64), &mut io::sink())?;
            if copied < n as u64 {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
            }
            Ok(())
        };
        match ty {
            1 => fixed(1, self),
            2 => fixed(2, self),
            3 | 5 => fixed(4, self),
            4 | 6 => fixed(8, self),
            7 => {
                let n = self.length()?;
                fixed(n, self)
            }
            8 => {
                let n = u16::from_be_bytes(self.bytes()?) as usize;
                fixed(n, self)
            }
            9 => {
                let element = self.u8()?;
                let n = self.length()?;
                for _ in 0..n {
                    self.skip(element, depth + 1)?;
                }
                Ok(())
            }
            10 => loop {
                let t = self.u8()?;
                if t == 0 {
                    return Ok(());
                }
                let n = u16::from_be_bytes(self.bytes()?) as usize;
                fixed(n, self)?;
                self.skip(t, depth + 1)?;
            },
            11 => {
                let n = self.length()?;
                fixed(n * 4, self)
            }
            12 => {
                let n = self.length()?;
                fixed(n * 8, self)
            }
            _ => Err(NbtError::Corrupt(format!("Unknown NBT tag type {ty}"))),
        }
    }

    fn tag(&mut self, ty: u8, depth: u32, place: Place) -> Result<Tag, NbtError> {
        if depth > 512 {
            return Err(NbtError::Corrupt("NBT nested too deeply".into()));
        }
        Ok(match ty {
            1 => Tag::Byte(self.u8()? as i8),
            2 => Tag::Short(i16::from_be_bytes(self.bytes()?)),
            3 => Tag::Int(self.i32()?),
            4 => Tag::Long(i64::from_be_bytes(self.bytes()?)),
            5 => Tag::Float(f32::from_be_bytes(self.bytes()?)),
            6 => Tag::Double(f64::from_be_bytes(self.bytes()?)),
            7 => {
                let n = self.length()?;
                Tag::ByteArray(self.array::<1, i8>(n, |b| b[0] as i8)?)
            }
            8 => Tag::String(self.utf()?),
            9 => {
                let element = self.u8()?;
                let n = self.length()?;
                let mut list = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    list.push(self.tag(element, depth + 1, place.element())?);
                }
                Tag::List(list)
            }
            10 => Tag::Compound(self.compound(depth + 1, place)?),
            11 => {
                let n = self.length()?;
                Tag::IntArray(self.array::<4, i32>(n, i32::from_be_bytes)?)
            }
            12 => {
                let n = self.length()?;
                Tag::LongArray(self.array::<8, i64>(n, i64::from_be_bytes)?)
            }
            _ => return Err(NbtError::Corrupt(format!("Unknown NBT tag type {ty}"))),
        })
    }

    fn compound(&mut self, depth: u32, place: Place) -> Result<Compound, NbtError> {
        let mut map = Compound::default();
        loop {
            let ty = self.u8()?;
            if ty == 0 {
                return Ok(map);
            }
            let name = self.utf()?;
            if place.skips(&name) {
                self.skip(ty, depth)?;
                continue;
            }
            let value = self.tag(ty, depth, place.child(&name))?;
            map.put(name, value);
        }
    }
}

/// Modified UTF-8 (zero as two bytes, characters outside the BMP as surrogate pairs) into a `String`.
fn decode_modified_utf8(b: &[u8]) -> Option<String> {
    let mut units = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as u16;
        if c < 0x80 {
            units.push(c);
            i += 1;
        } else if c & 0xE0 == 0xC0 {
            let c2 = *b.get(i + 1)? as u16;
            if c2 & 0xC0 != 0x80 {
                return None;
            }
            units.push((c & 0x1F) << 6 | (c2 & 0x3F));
            i += 2;
        } else if c & 0xF0 == 0xE0 {
            let (c2, c3) = (*b.get(i + 1)? as u16, *b.get(i + 2)? as u16);
            if c2 & 0xC0 != 0x80 || c3 & 0xC0 != 0x80 {
                return None;
            }
            units.push((c & 0x0F) << 12 | (c2 & 0x3F) << 6 | (c3 & 0x3F));
            i += 3;
        } else {
            return None;
        }
    }
    Some(String::from_utf16_lossy(&units))
}
