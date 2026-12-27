//! Water and lava, drawn the way the game's LiquidBlockRenderer does: each corner of the surface takes the
//! average height of the fluid around it, so flowing water slopes smoothly instead of forming steps, and the
//! flowing texture is turned to run downstream.

use std::sync::Arc;

use crate::mesh::{Mesh, Quad, push};
use crate::minecraft::direction::Direction;
use crate::minecraft::models::{Baked, Fluid};
use crate::minecraft::textures::Textures;
use crate::minecraft::tints;
use crate::schematic::Schematic;

const SIDES: [Direction; 4] = [Direction::North, Direction::South, Direction::West, Direction::East];

/// A texture layer, its pixel grid and its mesh flags.
#[derive(Clone, Copy)]
struct Tex(u16, u8, u8);

pub struct FluidMesher<'a> {
    s: &'a Schematic,
    baked: &'a [Arc<Baked>],
    water_still: Tex,
    water_flow: Tex,
    water_overlay: Tex,
    lava_still: Tex,
    lava_flow: Tex,
}

impl<'a> FluidMesher<'a> {
    pub fn new(s: &'a Schematic, baked: &'a [Arc<Baked>], textures: &Textures) -> FluidMesher<'a> {
        let layer = |id: &str| {
            let l = textures.layer(id);
            Tex(l, textures.grid(l), Quad::flags(textures.kind(l), false))
        };
        FluidMesher {
            s,
            baked,
            water_still: layer("minecraft:block/water_still"),
            water_flow: layer("minecraft:block/water_flow"),
            water_overlay: layer("minecraft:block/water_overlay"),
            lava_still: layer("minecraft:block/lava_still"),
            lava_flow: layer("minecraft:block/lava_flow"),
        }
    }

    /// Adds the fluid in the block at x,y,z; ox,oy,oz move the schematic's centre to the origin.
    #[allow(clippy::too_many_arguments)]
    pub fn add(&self, mesh: &mut Mesh, x: i32, y: i32, z: i32, ox: f32, oy: f32, oz: f32) {
        let this = self.at(x, y, z).unwrap();
        let fluid = this.fluid.unwrap();
        let water = fluid == Fluid::Water;
        let out = if water { &mut mesh.translucent } else { &mut mesh.opaque };
        let tint = if water { tints::WATER } else { 0xFFFFFF };
        let (still, flowing) = if water { (self.water_still, self.water_flow) } else { (self.lava_still, self.lava_flow) };

        let (above, below) = (self.at(x, y + 1, z), self.at(x, y - 1, z));
        let up = !same(above, fluid);
        let down = !same(below, fluid) && !occludes(below);

        // each corner of the surface averages the heights of the four blocks around it
        let h = self.height(fluid, x, y, z);
        let (mut nw, mut ne, mut sw, mut se) = (1.0f32, 1.0f32, 1.0f32, 1.0f32);
        if h < 1.0 {
            let (hn, hs) = (self.height(fluid, x, y, z - 1), self.height(fluid, x, y, z + 1));
            let (hw, he) = (self.height(fluid, x - 1, y, z), self.height(fluid, x + 1, y, z));
            ne = self.corner(fluid, h, hn, he, x + 1, y, z - 1);
            nw = self.corner(fluid, h, hn, hw, x - 1, y, z - 1);
            se = self.corner(fluid, h, hs, he, x + 1, y, z + 1);
            sw = self.corner(fluid, h, hs, hw, x - 1, y, z + 1);
        }
        let (bx, by, bz) = (x as f32 + ox, y as f32 + oy, z as f32 + oz);
        let bottom = if down { 0.001f32 } else { 0.0 };
        let mut pos = [0.0f32; 12];

        if up && !(nw.min(ne).min(sw.min(se)) >= 1.0 && occludes(above)) {
            nw -= 0.001;
            ne -= 0.001;
            sw -= 0.001;
            se -= 0.001;
            let mut layer = still;
            let mut c = [0.0f32, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0];
            if let Some((fx, fz)) = self.flow(fluid, this, x, y, z) {
                // the flowing texture runs down its v axis; turn it to point the way the fluid flows
                layer = flowing;
                let angle = (fz as f64).atan2(fx as f64) - std::f64::consts::PI / 2.0;
                let (sn, cs) = (angle.sin() as f32 * 0.25, angle.cos() as f32 * 0.25);
                c = [
                    0.5 - cs - sn, 0.5 - cs + sn, 0.5 - cs + sn, 0.5 + cs + sn,
                    0.5 + cs + sn, 0.5 + cs - sn, 0.5 + cs - sn, 0.5 - cs - sn,
                ];
            }
            vertex(&mut pos, 0, bx, by + nw, bz);
            vertex(&mut pos, 1, bx, by + sw, bz + 1.0);
            vertex(&mut pos, 2, bx + 1.0, by + se, bz + 1.0);
            vertex(&mut pos, 3, bx + 1.0, by + ne, bz);
            emit(out, &pos, &c, layer, tint, Direction::Up.shade());
        }

        if down {
            vertex(&mut pos, 0, bx, by + bottom, bz + 1.0);
            vertex(&mut pos, 1, bx, by + bottom, bz);
            vertex(&mut pos, 2, bx + 1.0, by + bottom, bz);
            vertex(&mut pos, 3, bx + 1.0, by + bottom, bz + 1.0);
            emit(out, &pos, &[0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0], still, tint, Direction::Down.shade());
        }

        for d in SIDES {
            let n = self.at(x + d.dx(), y, z + d.dz());
            if same(n, fluid) || occludes(n) {
                continue;
            }
            let (h0, h1, x0, x1, z0, z1) = match d {
                Direction::North => (nw, ne, 0.0, 1.0, 0.001, 0.001),
                Direction::South => (se, sw, 1.0, 0.0, 0.999, 0.999),
                Direction::West => (sw, nw, 0.001, 0.001, 1.0, 0.0),
                _ => (ne, se, 0.999, 0.999, 0.0, 1.0),
            };
            vertex(&mut pos, 0, bx + x0, by + h0, bz + z0);
            vertex(&mut pos, 1, bx + x1, by + h1, bz + z1);
            vertex(&mut pos, 2, bx + x1, by + bottom, bz + z1);
            vertex(&mut pos, 3, bx + x0, by + bottom, bz + z0);
            // the sides show the top-left quarter of the flowing texture, cut off at the surface
            let c = [0.0, (1.0 - h0) * 0.5, 0.5, (1.0 - h1) * 0.5, 0.5, 0.5, 0.0, 0.5];
            let layer = if water && n.is_some_and(|n| n.water_overlay) { self.water_overlay } else { flowing };
            emit(out, &pos, &c, layer, tint, d.shade());
        }
    }

    fn at(&self, x: i32, y: i32, z: i32) -> Option<&'a Baked> {
        let id = self.s.get(x, y, z);
        if id == 0 { None } else { Some(&self.baked[id as usize]) }
    }

    /// Surface height of the block (1 with the same fluid above), 0 for open space, -1 for solid blocks.
    fn height(&self, fluid: Fluid, x: i32, y: i32, z: i32) -> f32 {
        let b = self.at(x, y, z);
        if same(b, fluid) {
            return if same(self.at(x, y + 1, z), fluid) { 1.0 } else { amount(b.unwrap()) as f32 / 9.0 };
        }
        if b.is_some_and(|b| b.solid) { -1.0 } else { 0.0 }
    }

    /// Height of one surface corner from the block, its two neighbours on that corner, and the diagonal one.
    #[allow(clippy::too_many_arguments)]
    fn corner(&self, fluid: Fluid, h: f32, h1: f32, h2: f32, cx: i32, y: i32, cz: i32) -> f32 {
        if h1 >= 1.0 || h2 >= 1.0 {
            return 1.0;
        }
        let mut sum = [0.0f32; 2];
        if h1 > 0.0 || h2 > 0.0 {
            let hd = self.height(fluid, cx, y, cz);
            if hd >= 1.0 {
                return 1.0;
            }
            weigh(&mut sum, hd);
        }
        weigh(&mut sum, h);
        weigh(&mut sum, h2);
        weigh(&mut sum, h1);
        sum[0] / sum[1]
    }

    /// Which way (x, z) the fluid runs, from the levels around it, or `None` when it stands still.
    fn flow(&self, fluid: Fluid, this: &Baked, x: i32, y: i32, z: i32) -> Option<(f32, f32)> {
        let own = amount(this) as f32 / 9.0;
        let (mut fx, mut fz) = (0.0f32, 0.0f32);
        for d in SIDES {
            let n = self.at(x + d.dx(), y, z + d.dz());
            if let Some(nf) = n.and_then(|n| n.fluid)
                && nf != fluid
            {
                continue;
            }
            let mut diff = 0.0f32;
            if same(n, fluid) {
                diff = own - amount(n.unwrap()) as f32 / 9.0;
            } else if n.is_none_or(|n| !n.solid) {
                // open space: fluid pours over the edge when there is more of it below
                let under = self.at(x + d.dx(), y - 1, z + d.dz());
                if same(under, fluid) {
                    diff = own - (amount(under.unwrap()) as f32 / 9.0 - 8.0 / 9.0);
                }
            }
            fx += d.dx() as f32 * diff;
            fz += d.dz() as f32 * diff;
        }
        if fx * fx + fz * fz < 1e-10 { None } else { Some((fx, fz)) }
    }
}

fn vertex(pos: &mut [f32; 12], i: usize, x: f32, y: f32, z: f32) {
    pos[i * 3..i * 3 + 3].copy_from_slice(&[x, y, z]);
}

fn same(b: Option<&Baked>, fluid: Fluid) -> bool {
    b.is_some_and(|b| b.fluid == Some(fluid))
}

fn occludes(b: Option<&Baked>) -> bool {
    b.is_some_and(|b| b.occludes)
}

/// How much fluid a block holds, 1 to 8 like the game: sources and falling fluid are full.
fn amount(b: &Baked) -> i32 {
    let level = b.fluid_level as i32;
    if level == 0 || level >= 8 { 8 } else { 8 - level }
}

/// Nearly full blocks count ten times as much, so pools stay flat up to their edges.
fn weigh(sum: &mut [f32; 2], h: f32) {
    if h >= 0.8 {
        sum[0] += h * 10.0;
        sum[1] += 10.0;
    } else if h >= 0.0 {
        sum[0] += h;
        sum[1] += 1.0;
    }
}

fn emit(out: &mut Vec<Quad>, pos: &[f32; 12], uv: &[f32; 8], layer: Tex, tint: u32, shade: f32) {
    let mut rgb = [0.0f32; 12];
    for i in 0..4 {
        rgb[i * 3] = ((tint >> 16) & 255) as f32 / 255.0 * shade;
        rgb[i * 3 + 1] = ((tint >> 8) & 255) as f32 / 255.0 * shade;
        rgb[i * 3 + 2] = (tint & 255) as f32 / 255.0 * shade;
    }
    push(out, pos, uv, layer.0, layer.1, layer.2, &rgb);
}
