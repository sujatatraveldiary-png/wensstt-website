//! Quads ready for the rasterizer, in a compact form: a whole schematic's mesh is cached between rotations,
//! so its size decides how many meshes fit in memory.

use crate::minecraft::textures::Kind;

mod fluid;
mod mesher;

pub use mesher::Mesher;

/// One textured face, 80 bytes (the Java version used 216: two triangles of nine floats per vertex).
/// Corners are in Minecraft's face order: top-left, bottom-left, bottom-right, top-right.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct Quad {
    /// Corner positions, schematic centred on the origin.
    pub pos: [[f32; 3]; 4],
    /// Corner texture coordinates, stored as `(uv + 1) * 16384` (see `encode_uv`).
    pub uv: [[u16; 2]; 4],
    pub layer: u16,
    /// The layer's original pixel grid, packed as `log2(width) + 7 * log2(height)`.
    pub grid: u8,
    /// `SOLID`: drawn ignoring the texture's transparency (chests, banners...). `CUTOUT`: the texture has
    /// see-through pixels that must be cut out (leaves, glass); without either flag the face is fully opaque.
    pub flags: u8,
    /// Corner colours: tint times face shade times corner shading.
    pub rgb: [[u8; 3]; 4],
}

const _: () = assert!(std::mem::size_of::<Quad>() == 80);

impl Quad {
    pub const SOLID: u8 = 1;
    pub const CUTOUT: u8 = 2;

    /// Flags for a face with this texture kind.
    pub fn flags(kind: Kind, solid: bool) -> u8 {
        if solid {
            Quad::SOLID
        } else if kind == Kind::Cutout {
            Quad::CUTOUT
        } else {
            0
        }
    }

    pub fn uv(&self, corner: usize) -> [f32; 2] {
        [decode_uv(self.uv[corner][0]), decode_uv(self.uv[corner][1])]
    }

    pub fn solid(&self) -> bool {
        self.flags & Self::SOLID != 0
    }

    pub fn cutout(&self) -> bool {
        self.flags & Self::CUTOUT != 0
    }
}

/// Texture coordinates in [-1, 3) with steps of 1/16384: block and entity textures stay within 0..1, and
/// multiples of 1/256 (a sixteenth of a pixel of a 16x16 texture) are kept exactly.
pub fn encode_uv(v: f32) -> u16 {
    ((v + 1.0) * 16384.0).round().clamp(0.0, 65535.0) as u16
}

pub fn decode_uv(v: u16) -> f32 {
    v as f32 / 16384.0 - 1.0
}

/// Colour channel 0..1 to a byte, rounded the way the Java reference data was.
pub fn encode_color(c: f32) -> u8 {
    (c * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8
}

/// Solid and cut-out faces go in `opaque`; see-through faces (water, stained glass) go in `translucent` so
/// they can be sorted back to front for each camera angle.
#[derive(Default)]
pub struct Mesh {
    pub opaque: Vec<Quad>,
    pub translucent: Vec<Quad>,
    pub size: [f32; 3],
}

impl Mesh {
    pub fn quads(&self) -> usize {
        self.opaque.len() + self.translucent.len()
    }

    /// Memory held by the mesh, for the byte-limited cache.
    pub fn bytes(&self) -> usize {
        (self.opaque.capacity() + self.translucent.capacity()) * std::mem::size_of::<Quad>()
    }
}

/// Adds a quad from block-unit corners already moved into place.
pub fn push(out: &mut Vec<Quad>, pos: &[f32; 12], uv: &[f32; 8], layer: u16, grid: u8, flags: u8, rgb: &[f32; 12]) {
    out.push(Quad {
        pos: std::array::from_fn(|i| [pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]]),
        uv: std::array::from_fn(|i| [encode_uv(uv[i * 2]), encode_uv(uv[i * 2 + 1])]),
        layer,
        grid,
        flags,
        rgb: std::array::from_fn(|i| [encode_color(rgb[i * 3]), encode_color(rgb[i * 3 + 1]), encode_color(rgb[i * 3 + 2])]),
    });
}
