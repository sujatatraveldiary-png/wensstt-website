use std::sync::Arc;

use crate::mesh::fluid::FluidMesher;
use crate::mesh::{Mesh, Quad, push};
use crate::minecraft::block_entities::{self, BlockEntities};
use crate::minecraft::direction::Direction;
use crate::minecraft::models::{Baked, BlockModels, Quad as ModelQuad};
use crate::minecraft::textures::Kind;
use crate::schematic::{BlockState, Schematic};

const AO_LEVELS: [f32; 4] = [0.45, 0.62, 0.8, 1.0];

/// Builds the quads for a whole schematic, skipping faces that are hidden behind other blocks.
pub struct Mesher {
    models: Arc<BlockModels>,
    block_entities: Arc<BlockEntities>,
}

impl Mesher {
    pub fn new(models: Arc<BlockModels>, block_entities: Arc<BlockEntities>) -> Mesher {
        Mesher { models, block_entities }
    }

    pub fn build(&self, s: &Schematic) -> Mesh {
        let palette = &s.palette;
        let baked: Vec<Arc<Baked>> = palette.iter().map(|st| self.models.get(st)).collect();
        let special: Vec<bool> = palette.iter().map(block_entities::draws).collect();
        let fluids = FluidMesher::new(s, &baked, self.models.textures());
        self.block_entities.prepare(s.block_entities().values());

        let mut mesh = Mesh { size: [s.size_x as f32, s.size_y as f32, s.size_z as f32], ..Default::default() };
        let (ox, oy, oz) = (-(s.size_x as f32) / 2.0, -(s.size_y as f32) / 2.0, -(s.size_z as f32) / 2.0);

        let mut pos = [0.0f32; 12];
        let mut rgb = [0.0f32; 12];
        for y in 0..s.size_y as i32 {
            for z in 0..s.size_z as i32 {
                for x in 0..s.size_x as i32 {
                    let id = s.get(x, y, z);
                    if id == 0 {
                        continue;
                    }
                    let b = &baked[id as usize];
                    if b.invisible {
                        continue;
                    }
                    let state = &palette[id as usize];

                    for q in &b.quads {
                        if let Some(c) = q.cullface {
                            let nid = s.get(x + c.dx(), y + c.dy(), z + c.dz());
                            if nid != 0 {
                                let n = &baked[nid as usize];
                                if n.occludes
                                    || (b.self_culling && nid == id)
                                    || (b.self_culling && n.self_culling && same_family(state, &palette[nid as usize]))
                                {
                                    continue;
                                }
                            }
                        }
                        let r = ((q.tint >> 16) & 255) as f32 / 255.0 * q.shade;
                        let g = ((q.tint >> 8) & 255) as f32 / 255.0 * q.shade;
                        let bl = (q.tint & 255) as f32 / 255.0 * q.shade;
                        for i in 0..4 {
                            let ao = if b.ambient_occlusion && q.axis_aligned { ao(s, &baked, x, y, z, q, i) } else { 1.0 };
                            rgb[i * 3] = r * ao;
                            rgb[i * 3 + 1] = g * ao;
                            rgb[i * 3 + 2] = bl * ao;
                            pos[i * 3] = q.pos[i * 3] + x as f32 + ox;
                            pos[i * 3 + 1] = q.pos[i * 3 + 1] + y as f32 + oy;
                            pos[i * 3 + 2] = q.pos[i * 3 + 2] + z as f32 + oz;
                        }
                        let out = if q.kind == Kind::Translucent { &mut mesh.translucent } else { &mut mesh.opaque };
                        push(out, &pos, &q.uv, q.layer, q.grid, Quad::flags(q.kind, q.solid), &rgb);
                    }

                    // chests, heads, banners...: drawn whole, without hiding faces or corner shading
                    if special[id as usize] {
                        for q in self.block_entities.quads(state, s.block_entity(x, y, z)).iter() {
                            for i in 0..4 {
                                rgb[i * 3] = ((q.tint >> 16) & 255) as f32 / 255.0 * q.shade;
                                rgb[i * 3 + 1] = ((q.tint >> 8) & 255) as f32 / 255.0 * q.shade;
                                rgb[i * 3 + 2] = (q.tint & 255) as f32 / 255.0 * q.shade;
                                pos[i * 3] = q.pos[i * 3] + x as f32 + ox;
                                pos[i * 3 + 1] = q.pos[i * 3 + 1] + y as f32 + oy;
                                pos[i * 3 + 2] = q.pos[i * 3 + 2] + z as f32 + oz;
                            }
                            let out = if q.kind == Kind::Translucent { &mut mesh.translucent } else { &mut mesh.opaque };
                            push(out, &pos, &q.uv, q.layer, q.grid, Quad::flags(q.kind, q.solid), &rgb);
                        }
                    }

                    if b.fluid.is_some() {
                        fluids.add(&mut mesh, x, y, z, ox, oy, oz);
                    }
                }
            }
        }
        mesh.opaque.shrink_to_fit();
        mesh.translucent.shrink_to_fit();
        mesh
    }
}

/// Stained glass of different colours still hides the faces between them, like in game.
fn same_family(a: &BlockState, b: &BlockState) -> bool {
    a.path().ends_with("stained_glass") && b.path().ends_with("stained_glass")
}

/// Minecraft-style corner darkening, from the three blocks touching each corner of a face.
fn ao(s: &Schematic, baked: &[Arc<Baked>], x: i32, y: i32, z: i32, q: &ModelQuad, corner: usize) -> f32 {
    let d = q.facing;
    let (nx, ny, nz) = (x + d.dx(), y + d.dy(), z + d.dz());
    let (px, py, pz) = (q.pos[corner * 3], q.pos[corner * 3 + 1], q.pos[corner * 3 + 2]);
    let side = |v: f32| if v > 0.5 { 1 } else { -1 };
    let (ay, bx) = (0, 0);
    let (mut ax, mut az, mut by, mut bz) = (0, 0, 0, 0);
    match d {
        Direction::Up | Direction::Down => (ax, bz) = (side(px), side(pz)),
        Direction::North | Direction::South => (ax, by) = (side(px), side(py)),
        Direction::West | Direction::East => (az, by) = (side(pz), side(py)),
    }
    let s1 = solid(s, baked, nx + ax, ny + ay, nz + az);
    let s2 = solid(s, baked, nx + bx, ny + by, nz + bz);
    let c = solid(s, baked, nx + ax + bx, ny + ay + by, nz + az + bz);
    let level = if s1 && s2 { 0 } else { 3 - (s1 as usize + s2 as usize + c as usize) };
    AO_LEVELS[level]
}

fn solid(s: &Schematic, baked: &[Arc<Baked>], x: i32, y: i32, z: i32) -> bool {
    let id = s.get(x, y, z);
    id != 0 && baked[id as usize].occludes
}
