//! `.litematic` reading. All regions are merged into the box that encloses them.

mod block_state;
pub mod nbt;

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::io::Read;

pub use block_state::BlockState;
use nbt::{Compound, NbtError, Tag};

/// Why a schematic could not be read.
#[derive(Debug)]
pub enum SchematicError {
    /// Bigger than the configured limit (sizes are the enclosing box of all regions).
    TooBig { size_x: u64, size_y: u64, size_z: u64, limit: u64 },
    /// Not gzip or cut short: not a `.litematic` file at all.
    Invalid(String),
    /// A readable file with something wrong inside; the message is shown to the user.
    Other(String),
}

impl SchematicError {
    fn other(m: &str) -> Self {
        SchematicError::Other(m.to_string())
    }
}

impl fmt::Display for SchematicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SchematicError::TooBig { size_x, size_y, size_z, .. } => {
                write!(f, "Schematic is too big: {size_x} x {size_y} x {size_z}")
            }
            SchematicError::Invalid(m) | SchematicError::Other(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for SchematicError {}

impl From<NbtError> for SchematicError {
    fn from(e: NbtError) -> Self {
        match e {
            NbtError::Invalid(m) => SchematicError::Invalid(m),
            NbtError::Corrupt(m) => SchematicError::Other(m),
        }
    }
}

/// A `.litematic` file read into one block grid.
/// Grid index = `(y * size_z + z) * size_x + x`, value = index into `palette` (0 is always air).
pub struct Schematic {
    pub name: String,
    pub author: String,
    pub size_x: u32,
    pub size_y: u32,
    pub size_z: u32,
    pub palette: Vec<BlockState>,
    blocks: Vec<u16>,
    block_entities: HashMap<u32, Compound>,
    block_count: u64,
}

impl Schematic {
    pub fn volume(&self) -> u64 {
        self.size_x as u64 * self.size_y as u64 * self.size_z as u64
    }

    /// Number of non-air blocks.
    pub fn block_count(&self) -> u64 {
        self.block_count
    }

    /// The whole grid in index order.
    pub fn blocks(&self) -> &[u16] {
        &self.blocks
    }

    /// How many times each palette entry appears in the grid (index 0 is air).
    pub fn palette_counts(&self) -> Vec<u64> {
        let mut counts = vec![0u64; self.palette.len()];
        for &b in &self.blocks {
            counts[b as usize] += 1;
        }
        counts
    }

    fn index(&self, x: i32, y: i32, z: i32) -> Option<usize> {
        if x < 0 || y < 0 || z < 0 || x as u32 >= self.size_x || y as u32 >= self.size_y || z as u32 >= self.size_z {
            return None;
        }
        Some(((y as usize * self.size_z as usize) + z as usize) * self.size_x as usize + x as usize)
    }

    /// Palette index of the block at x,y,z; 0 (air) outside the grid.
    pub fn get(&self, x: i32, y: i32, z: i32) -> u16 {
        self.index(x, y, z).map_or(0, |i| self.blocks[i])
    }

    /// Saved block entity data at x,y,z (banner patterns, head skins, pot sherds, sign text), if any.
    /// Only kept for blocks whose looks depend on it.
    pub fn block_entity(&self, x: i32, y: i32, z: i32) -> Option<&Compound> {
        self.index(x, y, z).and_then(|i| self.block_entities.get(&(i as u32)))
    }

    /// All kept block entity data, keyed by grid index.
    pub fn block_entities(&self) -> &HashMap<u32, Compound> {
        &self.block_entities
    }

    /// Reads a `.litematic` file. `max_volume` is the largest allowed enclosing box
    /// (width * height * length), checked before any blocks are read.
    pub fn read(input: impl Read, max_volume: u64) -> Result<Schematic, SchematicError> {
        let root = nbt::read_compressed(input)?;
        if root.get("Regions").is_none() {
            return Err(SchematicError::other("This doesn't look like a Litematica schematic (no regions found)."));
        }
        let meta = root.compound("Metadata");
        let regions = root.compound("Regions");
        if regions.is_empty() {
            return Err(SchematicError::other("This schematic has no regions."));
        }

        // Work out where each region sits and the box enclosing all of them.
        struct Region<'a> {
            tag: &'a Compound,
            min: [i64; 3],
            size: [i64; 3],
        }
        let mut list = Vec::new();
        let (mut min, mut max) = ([i64::MAX; 3], [i64::MIN; 3]);
        for (_, o) in regions.iter() {
            let Tag::Compound(region) = o else { continue };
            let (pos, size) = (region.compound("Position"), region.compound("Size"));
            let p = ["x", "y", "z"].map(|k| pos.get_int(k, 0) as i64);
            let s = ["x", "y", "z"].map(|k| size.get_int(k, 0) as i64);
            if s.contains(&0) {
                continue;
            }
            // a negative size means the region extends from its position towards negative coordinates
            let r_min: [i64; 3] = std::array::from_fn(|i| if s[i] < 0 { p[i] + s[i] + 1 } else { p[i] });
            let r_size = s.map(i64::abs);
            for i in 0..3 {
                min[i] = min[i].min(r_min[i]);
                max[i] = max[i].max(r_min[i] + r_size[i]);
            }
            list.push(Region { tag: region, min: r_min, size: r_size });
        }
        if list.is_empty() {
            return Err(SchematicError::other("This schematic is empty."));
        }
        let [lx, ly, lz]: [u64; 3] = std::array::from_fn(|i| (max[i] - min[i]) as u64);
        if lx > 100_000 || ly > 100_000 || lz > 100_000 || lx * ly * lz > max_volume {
            return Err(SchematicError::TooBig { size_x: lx, size_y: ly, size_z: lz, limit: max_volume });
        }
        let (size_x, size_y, size_z) = (lx as usize, ly as usize, lz as usize);

        let mut palette = vec![BlockState::air()];
        let mut palette_index: HashMap<BlockState, u16> = HashMap::from([(BlockState::air(), 0)]);
        let mut blocks = vec![0u16; size_x * size_y * size_z];
        let mut block_entities = HashMap::new();

        for r in &list {
            let region_palette = r.tag.list("BlockStatePalette");
            let Some(Tag::LongArray(states)) = r.tag.get("BlockStates") else { continue };
            if region_palette.is_empty() {
                continue;
            }

            // map the region's palette onto the merged palette
            let mut remap = Vec::with_capacity(region_palette.len());
            for entry in region_palette {
                let state = to_state(entry);
                if state.is_air() {
                    remap.push(0u16);
                    continue;
                }
                let next = palette.len();
                let index = match palette_index.get(&state) {
                    Some(&i) => i,
                    None => {
                        if next > u16::MAX as usize {
                            return Err(SchematicError::other("This schematic has too many different blocks."));
                        }
                        palette_index.insert(state.clone(), next as u16);
                        palette.push(state);
                        next as u16
                    }
                };
                remap.push(index);
            }

            // Litematica packs palette indices tightly into longs, values may span two longs
            let bits = 2u32.max(32 - ((region_palette.len() - 1) as u32).leading_zeros());
            let mask = (1u64 << bits) - 1;
            let total = (r.size[0] * r.size[1] * r.size[2]) as u64;
            if (total * bits as u64).div_ceil(64) > states.len() as u64 {
                return Err(SchematicError::other("Corrupt schematic: block data is too short."));
            }
            let o: [usize; 3] = std::array::from_fn(|i| (r.min[i] - min[i]) as usize);
            let mut index = 0u64;
            for y in 0..r.size[1] as usize {
                for z in 0..r.size[2] as usize {
                    let row = ((o[1] + y) * size_z + (o[2] + z)) * size_x + o[0];
                    for x in 0..r.size[0] as usize {
                        let bit = index * bits as u64;
                        let start = (bit >> 6) as usize;
                        let end = ((bit + bits as u64 - 1) >> 6) as usize;
                        let offset = (bit & 63) as u32;
                        let value = if start == end {
                            (states[start] as u64 >> offset) & mask
                        } else {
                            ((states[start] as u64 >> offset) | ((states[end] as u64) << (64 - offset))) & mask
                        };
                        let mapped = remap.get(value as usize).copied().unwrap_or(0);
                        if mapped != 0 {
                            blocks[row + x] = mapped;
                        }
                        index += 1;
                    }
                }
            }

            // block entity positions are relative to the region's minimum corner, like the block grid
            for o_tag in r.tag.list("TileEntities") {
                let Tag::Compound(tag) = o_tag else { continue };
                let (x, y, z) = (tag.get_int("x", -1) as i64, tag.get_int("y", -1) as i64, tag.get_int("z", -1) as i64);
                if x < 0 || y < 0 || z < 0 || x >= r.size[0] || y >= r.size[1] || z >= r.size[2] {
                    continue;
                }
                let i = ((o[1] + y as usize) * size_z + (o[2] + z as usize)) * size_x + o[0] + x as usize;
                if blocks[i] != 0 && keeps_block_entity(palette[blocks[i] as usize].path()) {
                    block_entities.insert(i as u32, tag.clone());
                }
            }
        }

        let block_count = blocks.iter().filter(|&&b| b != 0).count() as u64;
        Ok(Schematic {
            name: java_trim(meta.get_string("Name", "")).to_string(),
            author: java_trim(meta.get_string("Author", "")).to_string(),
            size_x: size_x as u32,
            size_y: size_y as u32,
            size_z: size_z as u32,
            palette,
            blocks,
            block_entities,
            block_count,
        })
    }
}

/// Whether a block's looks depend on its block entity data.
fn keeps_block_entity(path: &str) -> bool {
    path.ends_with("banner") || path.ends_with("_head") || path.ends_with("_skull") || path == "decorated_pot" || path.ends_with("sign")
}

fn to_state(tag: &Tag) -> BlockState {
    let Tag::Compound(tag) = tag else { return BlockState::air() };
    let name = tag.get_string("Name", "minecraft:air");
    let props: BTreeMap<String, String> = tag.compound("Properties").iter().map(|(k, v)| (k.to_string(), v.to_java_string())).collect();
    BlockState::new(name, props)
}

/// Java's `String.trim()`: strips every character up to and including the space.
fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mossy_flamer() -> Vec<u8> {
        std::fs::read("../cache/schematics/1557083532583505990.litematic").expect("cached MossyFlamer schematic")
    }

    #[test]
    fn rejects_files_that_are_not_gzip() {
        assert!(matches!(Schematic::read(&b"hello, not a schematic"[..], u64::MAX), Err(SchematicError::Invalid(_))));
    }

    #[test]
    fn rejects_cut_short_files() {
        let bytes = mossy_flamer();
        assert!(matches!(Schematic::read(&bytes[..bytes.len() / 2], u64::MAX), Err(SchematicError::Invalid(_))));
    }

    #[test]
    fn too_big_reports_the_enclosing_box() {
        match Schematic::read(&mossy_flamer()[..], 1000) {
            Err(SchematicError::TooBig { size_x: 74, size_y: 41, size_z: 73, limit: 1000 }) => {}
            other => panic!("expected TooBig, got {:?}", other.err()),
        }
    }
}
