//! CPU rasterizer: draws a mesh the way `GpuRenderer.java` did on the graphics card, so pictures look the
//! same without a GPU.
//!
//! - The picture is split into 64x64 tiles. Faces are sorted into the tiles they touch, then tiles are
//!   drawn in parallel, each with its own small sample buffer.
//! - Every pixel has 8 samples at the standard 8x MSAA positions, like the Java version's multisampled
//!   framebuffer. A face is shaded once per pixel (at the pixel centre) and written to the samples it
//!   covers. Coverage uses exact integer edge tests with 1/256-pixel vertex snapping, like GPU rasterizers.
//! - Pass 1, solid and cut-out faces in mesh order, with a "less or equal" depth test. Cut-out faces turn
//!   alpha into sample coverage (alpha to coverage). A depth-only pre-pass over the fully opaque faces
//!   first finds the front-most surface, so hidden pixels are never textured; this gives the same result
//!   as drawing in order, since the last face at the nearest depth wins either way.
//! - Pass 2, see-through faces sorted back to front and blended, without writing depth.
//! - Samples are averaged, then edge colours are un-premultiplied against the transparent background,
//!   as `toImage` did.
//! - Fully opaque faces pointing away from the camera are skipped (always hidden behind their block's own
//!   front faces). Cut-out and see-through faces are kept: the Java version drew both sides, and the back
//!   faces of glass and water show through.

pub mod camera;
mod texture;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;

use crate::mesh::{Mesh, Quad};
use crate::minecraft::textures::Layer;
use crate::ms;
use texture::Filter;

const TILE: usize = 64;
/// Size of the blocks a tile keeps its farthest depth for (hierarchical depth test).
const BLOCK: i64 = 8;
/// Vertex positions are snapped to 1/256 of a pixel.
const SUB: i64 = 256;

/// Standard 8x and 4x MSAA sample positions, in 1/16 pixel from the centre. The GPU placed them with y up
/// (OpenGL window coordinates); `render` flips them for our y-down rows. Measured against the Java renders,
/// the y-up placement matches edges clearly better.
const SAMPLES_8: [(i64, i64); 8] = [(1, -3), (-1, 3), (5, 1), (-3, -5), (-5, 5), (-7, -1), (3, 7), (7, -7)];
const SAMPLES_4: [(i64, i64); 4] = [(-2, -6), (6, -2), (-6, 2), (2, 6)];

#[derive(Clone)]
pub struct Options {
    /// Samples per pixel: 8 (as the Java version) or 4.
    pub samples: usize,
    pub cull_back_faces: bool,
    pub depth_prepass: bool,
    /// Set from another thread to stop the render early (`render` then returns `None`).
    pub cancel: Option<Arc<AtomicBool>>,
}

impl Default for Options {
    fn default() -> Self {
        Options { samples: 8, cull_back_faces: true, depth_prepass: true, cancel: None }
    }
}

/// A finished picture: straight (not premultiplied) RGBA, rows from the top.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Milliseconds per stage, for the `[timing]` line.
#[derive(Default, Debug, Clone, Copy)]
pub struct Timing {
    pub setup_ms: u128,
    pub sort_ms: u128,
    pub draw_ms: u128,
    pub quads_drawn: usize,
}

/// Renders the mesh as an isometric view, turned by `rotation` degrees around the vertical axis.
/// Returns `None` only when `opts.cancel` was set during the render.
pub fn render(mesh: &Mesh, layers: &[Arc<Layer>], rotation: i32, image_size: u32, opts: &Options) -> Option<(Picture, Timing)> {
    let start = Instant::now();
    let frame = camera::frame(mesh.size, rotation, image_size);
    let (width, height) = (frame.width as usize, frame.height as usize);
    let samples: &[(i64, i64)] = if opts.samples == 4 { &SAMPLES_4 } else { &SAMPLES_8 };
    let ctx = Ctx {
        mvp: frame.mvp,
        width,
        height,
        layers,
        samples: samples.len(),
        offsets: samples.iter().map(|&(x, y)| (x * SUB / 16, -y * SUB / 16)).collect(),
    };
    let mut timing = Timing::default();

    // faces turned away from the camera: the camera looks along -z in view space
    let to_camera = [frame.view[2], frame.view[6], frame.view[10]];
    let opaque: Vec<u32> = (0..mesh.opaque.len() as u32)
        .filter(|&i| {
            let q = &mesh.opaque[i as usize];
            !opts.cull_back_faces || q.cutout() || front_facing(q, to_camera)
        })
        .collect();
    timing.setup_ms = ms(start);

    // see-through faces, farthest first (view-space z of the centre of each face's first triangle's long
    // edge, like the Java version; a stable sort keeps mesh order for equal depths)
    let t = Instant::now();
    let mut translucent: Vec<u32> = (0..mesh.translucent.len() as u32).collect();
    let depth: Vec<f32> = mesh
        .translucent
        .iter()
        .map(|q| {
            let c = [(q.pos[0][0] + q.pos[2][0]) / 2.0, (q.pos[0][1] + q.pos[2][1]) / 2.0, (q.pos[0][2] + q.pos[2][2]) / 2.0];
            frame.view[2] * c[0] + frame.view[6] * c[1] + frame.view[10] * c[2]
        })
        .collect();
    translucent.sort_by(|&a, &b| depth[a as usize].total_cmp(&depth[b as usize]));
    drop(depth);
    timing.sort_ms = ms(t);

    let t = Instant::now();
    let (tiles_x, tiles_y) = (width.div_ceil(TILE), height.div_ceil(TILE));
    let opaque_bins = ctx.bin(&mesh.opaque, &opaque, tiles_x, tiles_y);
    let translucent_bins = ctx.bin(&mesh.translucent, &translucent, tiles_x, tiles_y);
    drop((opaque, translucent));
    timing.quads_drawn = opaque_bins.iter().chain(&translucent_bins).map(Vec::len).sum();

    let mut rgba = vec![0u8; width * height * 4];
    let out = OutPtr(rgba.as_mut_ptr());
    let cancelled = || opts.cancel.as_ref().is_some_and(|c| c.load(Ordering::Relaxed));
    #[cfg(not(target_arch = "wasm32"))]
    (0..tiles_x * tiles_y).into_par_iter().for_each_init(
        || TileBuf::new(ctx.samples),
        |buf, tile| {
            if cancelled() { return; }
            let (tx, ty) = (tile % tiles_x, tile / tiles_x);
            let rect = Rect { x0: tx * TILE, y0: ty * TILE, x1: ((tx + 1) * TILE).min(width), y1: ((ty + 1) * TILE).min(height) };
            ctx.draw_tile(mesh, &rect, &opaque_bins[tile], &translucent_bins[tile], opts.depth_prepass, buf);
            buf.resolve(&rect, width, &out, ctx.samples);
        },
    );
    #[cfg(target_arch = "wasm32")]
    {
        let mut buf = TileBuf::new(ctx.samples);
        for tile in 0..tiles_x * tiles_y {
            if cancelled() { return None; }
            let (tx, ty) = (tile % tiles_x, tile / tiles_x);
            let rect = Rect { x0: tx * TILE, y0: ty * TILE, x1: ((tx + 1) * TILE).min(width), y1: ((ty + 1) * TILE).min(height) };
            ctx.draw_tile(mesh, &rect, &opaque_bins[tile], &translucent_bins[tile], opts.depth_prepass, &mut buf);
            buf.resolve(&rect, width, &out, ctx.samples);
        }
    }
    timing.draw_ms = ms(t);
    if cancelled() {
        return None;
    }
    Some((Picture { width: width as u32, height: height as u32, rgba }, timing))
}

/// Whether a face's front (its corners run counter-clockwise seen from outside, as Minecraft lists them:
/// top-left, bottom-left, bottom-right) points towards the camera.
fn front_facing(q: &Quad, to_camera: [f32; 3]) -> bool {
    let (p0, p1, p2) = (q.pos[0], q.pos[1], q.pos[2]);
    let a = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
    let b = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
    let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    n[0] * to_camera[0] + n[1] * to_camera[1] + n[2] * to_camera[2] > 0.0
}

/// Pointer to the output picture; tiles write disjoint pixels, so sharing it between threads is safe.
struct OutPtr(*mut u8);
unsafe impl Sync for OutPtr {}
unsafe impl Send for OutPtr {}

struct Rect {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
}

struct Ctx<'a> {
    mvp: camera::Mat4,
    width: usize,
    height: usize,
    layers: &'a [Arc<Layer>],
    samples: usize,
    /// sample offsets from the pixel centre, in 1/256 pixel
    offsets: Vec<(i64, i64)>,
}

/// A corner on screen: snapped position in 1/256 pixel (y down) and depth 0..1.
#[derive(Clone, Copy)]
struct Vertex {
    x: i64,
    y: i64,
    z: f32,
}

impl Ctx<'_> {
    fn project(&self, p: [f32; 3]) -> Vertex {
        let m = &self.mvp;
        let cx = m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12];
        let cy = m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13];
        let cz = m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14];
        // viewport transform (orthographic, so w is 1), then y flipped so rows run from the top
        let (hw, hh) = (self.width as f32 / 2.0, self.height as f32 / 2.0);
        let xw = hw * cx + hw;
        let yw = hh * cy + hh;
        let y_down = self.height as f32 - yw;
        Vertex { x: (xw * SUB as f32).round() as i64, y: (y_down * SUB as f32).round() as i64, z: 0.5 * cz + 0.5 }
    }

    /// Pixels whose samples a span of snapped coordinates can reach (samples sit 1/16 to 15/16 into a pixel).
    fn pixel_range(min: i64, max: i64) -> (i64, i64) {
        ((min + 15).div_euclid(SUB), max.div_euclid(SUB))
    }

    /// Face indices per tile, in the given order.
    fn bin(&self, quads: &[Quad], order: &[u32], tiles_x: usize, tiles_y: usize) -> Vec<Vec<u32>> {
        let mut bins = vec![Vec::new(); tiles_x * tiles_y];
        for &i in order {
            let v = quads[i as usize].pos.map(|p| self.project(p));
            let (x0, x1) = Self::pixel_range(v.iter().map(|v| v.x).min().unwrap(), v.iter().map(|v| v.x).max().unwrap());
            let (y0, y1) = Self::pixel_range(v.iter().map(|v| v.y).min().unwrap(), v.iter().map(|v| v.y).max().unwrap());
            let (x0, y0) = (x0.max(0), y0.max(0));
            let (x1, y1) = (x1.min(self.width as i64 - 1), y1.min(self.height as i64 - 1));
            if x0 > x1 || y0 > y1 {
                continue;
            }
            for ty in y0 as usize / TILE..=y1 as usize / TILE {
                for tx in x0 as usize / TILE..=x1 as usize / TILE {
                    bins[ty * tiles_x + tx].push(i);
                }
            }
        }
        bins
    }

    fn draw_tile(&self, mesh: &Mesh, rect: &Rect, opaque: &[u32], translucent: &[u32], prepass: bool, buf: &mut TileBuf) {
        buf.clear(rect, self.samples);
        if prepass {
            // Depth only: the nearest depth per sample doesn't depend on drawing order, so draw nearest
            // first. Faces that fully cover a block lower its depth bound, and the many faces behind them
            // are then skipped a block at a time.
            let mut order = std::mem::take(&mut buf.order);
            order.clear();
            for &i in opaque {
                let q = &mesh.opaque[i as usize];
                if !q.cutout() {
                    let v = q.pos.map(|p| self.project(p));
                    order.push((v.iter().map(|v| v.z).fold(f32::MAX, f32::min), i, v));
                }
            }
            order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            for (_, i, v) in &order {
                self.draw_quad_at(&mesh.opaque[*i as usize], v, Mode::Depth, rect, buf);
            }
            buf.order = order;
        }
        for &i in opaque {
            self.draw_quad(&mesh.opaque[i as usize], Mode::Opaque, rect, buf);
        }
        for &i in translucent {
            self.draw_quad(&mesh.translucent[i as usize], Mode::Blend, rect, buf);
        }
    }

    fn draw_quad(&self, q: &Quad, mode: Mode, rect: &Rect, buf: &mut TileBuf) {
        let v = q.pos.map(|p| self.project(p));
        self.draw_quad_at(q, &v, mode, rect, buf);
    }

    fn draw_quad_at(&self, q: &Quad, v: &[Vertex; 4], mode: Mode, rect: &Rect, buf: &mut TileBuf) {
        // the whole face behind everything drawn where it lands: nothing to do (depth over a face lies
        // between its corners' depths)
        let near = v.iter().map(|v| v.z).fold(f32::MAX, f32::min) as f64 - 1e-6;
        let (x0, x1) = Self::pixel_range(v.iter().map(|v| v.x).min().unwrap(), v.iter().map(|v| v.x).max().unwrap());
        let (y0, y1) = Self::pixel_range(v.iter().map(|v| v.y).min().unwrap(), v.iter().map(|v| v.y).max().unwrap());
        let (x0, y0) = (x0.max(rect.x0 as i64), y0.max(rect.y0 as i64));
        let (x1, y1) = (x1.min(rect.x1 as i64 - 1), y1.min(rect.y1 as i64 - 1));
        if x0 > x1 || y0 > y1 || near > buf.region_max(x0 as usize, y0 as usize, x1 as usize, y1 as usize) as f64 {
            return;
        }
        // two triangles, as the GPU drew them: corners 0 1 2 and 0 2 3
        for tri in [[0, 1, 2], [0, 2, 3]] {
            if let Some(t) = Triangle::new(self, v, tri, rect) {
                self.draw_triangle(q, &t, mode, buf);
            }
        }
    }

    /// Walks the triangle's pixels in 8x8 blocks. A block is skipped when the triangle can't reach any of
    /// its samples, or when it is behind everything already drawn there (each block keeps its farthest
    /// depth, refreshed after every write); only the remaining blocks are tested pixel by pixel.
    fn draw_triangle(&self, q: &Quad, t: &Triangle, mode: Mode, buf: &mut TileBuf) {
        let mut shading: Option<Shading> = None;
        let align = |v: i64, origin: usize| v - (v - origin as i64).rem_euclid(BLOCK);
        let mut by = align(t.py0, buf.y0);
        while by <= t.py1 {
            let (ry0, ry1) = (by.max(t.py0), (by + BLOCK - 1).min(t.py1));
            let mut bx = align(t.px0, buf.x0);
            while bx <= t.px1 {
                let (rx0, rx1) = (bx.max(t.px0), (bx + BLOCK - 1).min(t.px1));
                let bound = buf.block_max(bx as usize, by as usize);
                if t.may_cover(rx0, ry0, rx1, ry1) && t.min_depth(rx0, ry0, rx1, ry1, self.samples) <= bound as f64 {
                    if self.draw_pixels(q, t, mode, buf, &mut shading, rx0, ry0, rx1, ry1) {
                        buf.refresh_block_max(bx as usize, by as usize);
                    }
                }
                bx += BLOCK;
            }
            by += BLOCK;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_pixels(
        &self,
        q: &Quad,
        t: &Triangle,
        mode: Mode,
        buf: &mut TileBuf,
        shading: &mut Option<Shading>,
        px0: i64,
        py0: i64,
        px1: i64,
        py1: i64,
    ) -> bool {
        let s = self.samples;
        let mut written = false;
        let mut row = [t.edges[0].at(px0, py0), t.edges[1].at(px0, py0), t.edges[2].at(px0, py0)];
        for py in py0..=py1 {
            // only the pixels of this row that some sample of the triangle can reach: each edge allows
            // a half-line of pixels, worked out exactly with integer division
            let (mut lo, mut hi) = (px0, px1);
            for k in 0..3 {
                let (v, step) = (row[k] + t.edges[k].max_offset, t.edges[k].step_x);
                if step > 0 {
                    lo = lo.max(px0 + (-v).div_euclid(step) + i64::from((-v).rem_euclid(step) != 0));
                } else if step < 0 {
                    hi = hi.min(px0 + v.div_euclid(-step));
                } else if v < 0 {
                    hi = lo - 1;
                }
            }
            if lo > hi {
                for k in 0..3 {
                    row[k] += t.edges[k].step_y;
                }
                continue;
            }
            let mut e: [i64; 3] = std::array::from_fn(|k| row[k] + t.edges[k].step_x * (lo - px0));
            for px in lo..=hi {
                let mask = t.coverage(&e, s);
                let pixel = buf.pixel(px as usize, py as usize);
                // depth in f64, rounded to f32 per sample: faces in the same plane then get exactly
                // the same depths whichever triangles they are cut into, so "less or equal" lets the
                // later one win cleanly instead of the two flickering through each other
                let zc = t.z.at(px as f64 + 0.5, py as f64 + 0.5);
                // behind every sample already there: nothing to test one by one
                if mask != 0 && zc - t.z_spread <= buf.pixel_max[pixel] as f64 {
                    let base = pixel * s;
                    let zs: [f32; 8] = std::array::from_fn(|k| (zc + t.z_offsets[k]) as f32);
                    let mut pass = 0u32;
                    for k in 0..s {
                        if mask & (1 << k) != 0 && zs[k] <= buf.depth[base + k] {
                            pass |= 1 << k;
                        }
                    }
                    if pass != 0 {
                        match mode {
                            Mode::Depth => {
                                for k in 0..s {
                                    if pass & (1 << k) != 0 {
                                        buf.depth[base + k] = zs[k];
                                    }
                                }
                                buf.update_pixel_max(pixel, s);
                                written = true;
                            }
                            Mode::Opaque | Mode::Blend => {
                                let sh = shading.get_or_insert_with(|| Shading::new(q, t));
                                if self.shade(q, sh, mode, px, py, pass, &zs, base, buf) {
                                    buf.update_pixel_max(pixel, s);
                                    written = true;
                                }
                            }
                        }
                    }
                }
                for k in 0..3 {
                    e[k] += t.edges[k].step_x;
                }
            }
            for k in 0..3 {
                row[k] += t.edges[k].step_y;
            }
        }
        written
    }

    #[allow(clippy::too_many_arguments)]
    /// Shades one pixel of a face and writes the samples in `mask`; true if depths were written.
    fn shade(&self, q: &Quad, sh: &Shading, mode: Mode, px: i64, py: i64, mask: u32, zs: &[f32; 8], base: usize, buf: &mut TileBuf) -> bool {
        let layer = &self.layers[q.layer as usize];
        let (xc, yc) = (px as f32 + 0.5, py as f32 + 0.5);
        let (u, v) = (sh.u.at(xc, yc), sh.v.at(xc, yc));
        let mut tex = sh.filter.sample(layer, u, v);
        if q.solid() {
            tex[3] = 1.0;
        }
        let rgb = [tex[0] * sh.r.at(xc, yc), tex[1] * sh.g.at(xc, yc), tex[2] * sh.b.at(xc, yc)];
        match mode {
            Mode::Opaque => {
                let mut mask = mask;
                let mut alpha = 255u8;
                if q.cutout() {
                    // Alpha to coverage: alpha becomes a ramp about one screen pixel wide. Its derivative is
                    // the GPU's "coarse" one: the same for a whole 2x2 pixel block, taken from the block's
                    // pixel with even column and even OpenGL row (rows count up from the bottom there).
                    let gl_row = self.height as i64 - 1 - py;
                    let base_gl = gl_row & !1;
                    let bx = ((px & !1) - px) as f32;
                    let by = (self.height as i64 - 1 - base_gl - py) as f32;
                    let alpha_at = |ox: f32, oy: f32| sh.filter.sample_alpha(layer, sh.u.at(xc + ox, yc + oy), sh.v.at(xc + ox, yc + oy));
                    let a0 = alpha_at(bx, by);
                    let fwidth = (alpha_at(bx + 1.0, by) - a0).abs() + (alpha_at(bx, by - 1.0) - a0).abs();
                    let a = (tex[3] - 0.5) / fwidth.max(1e-4) + 0.5;
                    if a <= 0.0 {
                        return false;
                    }
                    // The Java version asked for GL_SAMPLE_ALPHA_TO_ONE, but its pictures show the driver
                    // kept the ramp alpha in the samples, so cut-out edges stay slightly see-through.
                    alpha = unorm(a);
                    let n = ((a.min(1.0) * self.samples as f32 + 0.5) as usize).min(self.samples);
                    mask &= (1u32 << n) - 1;
                }
                let c = [unorm(rgb[0]), unorm(rgb[1]), unorm(rgb[2]), alpha];
                for k in 0..self.samples {
                    if mask & (1 << k) != 0 {
                        buf.color[base + k] = c;
                        buf.depth[base + k] = zs[k];
                    }
                }
                mask != 0
            }
            Mode::Blend => {
                let a = tex[3];
                if a < 0.01 {
                    return false;
                }
                let blend = |src: f32, dst: u8| unorm(src * a + dst as f32 / 255.0 * (1.0 - a));
                let over = |d: [u8; 4]| [blend(rgb[0], d[0]), blend(rgb[1], d[1]), blend(rgb[2], d[2]), unorm(a + d[3] as f32 / 255.0 * (1.0 - a))];
                // samples usually all hold the same colour: blend once and reuse the result
                let (mut last_dst, mut last_out) = (None, [0u8; 4]);
                for k in 0..self.samples {
                    if mask & (1 << k) != 0 {
                        let d = buf.color[base + k];
                        if last_dst != Some(d) {
                            last_out = over(d);
                            last_dst = Some(d);
                        }
                        buf.color[base + k] = last_out;
                    }
                }
                false
            }
            Mode::Depth => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Depth,
    Opaque,
    Blend,
}

/// A float 0..1 as a byte, rounded like the GPU's conversion to an 8-bit colour.
#[inline]
fn unorm(c: f32) -> u8 {
    (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// `E(x, y) = a*x + b*y + c` in 1/256-pixel units, positive inside. Exact integer maths, so neighbouring
/// triangles never both cover or both miss a sample on their shared edge.
#[derive(Clone, Copy)]
struct Edge {
    a: i64,
    b: i64,
    c: i64,
    step_x: i64,
    step_y: i64,
    /// value added for each sample, and the largest and smallest of those
    offsets: [i64; 8],
    max_offset: i64,
    min_offset: i64,
}

impl Edge {
    fn new(from: &Vertex, to: &Vertex, sign: i64, ctx: &Ctx) -> Edge {
        let a = (from.y - to.y) * sign;
        let b = (to.x - from.x) * sign;
        let c = (from.x * to.y - to.x * from.y) * sign;
        // samples exactly on an edge belong to the triangle only for "top-left" edges, so shared edges
        // are drawn once
        let top_left = a > 0 || (a == 0 && b > 0);
        let mut offsets = [0i64; 8];
        for (k, &(ox, oy)) in ctx.offsets.iter().enumerate() {
            offsets[k] = a * ox + b * oy;
        }
        let used = &offsets[..ctx.samples];
        Edge {
            a,
            b,
            c: c - if top_left { 0 } else { 1 },
            step_x: a * SUB,
            step_y: b * SUB,
            max_offset: *used.iter().max().unwrap(),
            min_offset: *used.iter().min().unwrap(),
            offsets,
        }
    }

    /// The edge value at a pixel's centre.
    fn at(&self, px: i64, py: i64) -> i64 {
        self.a * (px * SUB + SUB / 2) + self.b * (py * SUB + SUB / 2) + self.c
    }
}

/// `value(x, y) = at0 + dx * (x - x0) + dy * (y - y0)`, in pixels.
#[derive(Clone, Copy)]
struct Plane {
    x0: f32,
    y0: f32,
    at0: f32,
    dx: f32,
    dy: f32,
}

impl Plane {
    fn new(p: &[(f32, f32); 3], values: [f32; 3]) -> Plane {
        let (x0, y0) = (p[0].0 as f64, p[0].1 as f64);
        let (x1, y1) = (p[1].0 as f64 - x0, p[1].1 as f64 - y0);
        let (x2, y2) = (p[2].0 as f64 - x0, p[2].1 as f64 - y0);
        let (a1, a2) = (values[1] as f64 - values[0] as f64, values[2] as f64 - values[0] as f64);
        let det = x1 * y2 - x2 * y1;
        Plane {
            x0: x0 as f32,
            y0: y0 as f32,
            at0: values[0],
            dx: ((a1 * y2 - a2 * y1) / det) as f32,
            dy: ((x1 * a2 - x2 * a1) / det) as f32,
        }
    }

    #[inline]
    fn at(&self, x: f32, y: f32) -> f32 {
        self.at0 + self.dx * (x - self.x0) + self.dy * (y - self.y0)
    }
}

/// Depth over a triangle, in f64 (see `draw_triangle`).
#[derive(Clone, Copy)]
struct DepthPlane {
    x0: f64,
    y0: f64,
    at0: f64,
    dx: f64,
    dy: f64,
}

impl DepthPlane {
    fn new(p: &[(f32, f32); 3], values: [f32; 3]) -> DepthPlane {
        let (x0, y0) = (p[0].0 as f64, p[0].1 as f64);
        let (x1, y1) = (p[1].0 as f64 - x0, p[1].1 as f64 - y0);
        let (x2, y2) = (p[2].0 as f64 - x0, p[2].1 as f64 - y0);
        let (a1, a2) = (values[1] as f64 - values[0] as f64, values[2] as f64 - values[0] as f64);
        let det = x1 * y2 - x2 * y1;
        DepthPlane { x0, y0, at0: values[0] as f64, dx: (a1 * y2 - a2 * y1) / det, dy: (x1 * a2 - x2 * a1) / det }
    }

    #[inline]
    fn at(&self, x: f64, y: f64) -> f64 {
        self.at0 + self.dx * (x - self.x0) + self.dy * (y - self.y0)
    }
}

/// One triangle clipped to a tile, ready to rasterize.
struct Triangle {
    edges: [Edge; 3],
    z: DepthPlane,
    /// depth change from the pixel centre to each sample, and the largest change (plus a margin)
    z_offsets: [f64; 8],
    z_spread: f64,
    /// pixel corners (float) and the corner indices, for the shading planes
    points: [(f32, f32); 3],
    corners: [usize; 3],
    px0: i64,
    py0: i64,
    px1: i64,
    py1: i64,
}

impl Triangle {
    fn new(ctx: &Ctx, v: &[Vertex; 4], tri: [usize; 3], rect: &Rect) -> Option<Triangle> {
        let [a, b, c] = tri.map(|i| v[i]);
        let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        if area == 0 {
            return None;
        }
        let (x0, x1) = Ctx::pixel_range(a.x.min(b.x).min(c.x), a.x.max(b.x).max(c.x));
        let (y0, y1) = Ctx::pixel_range(a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y));
        let (px0, py0) = (x0.max(rect.x0 as i64), y0.max(rect.y0 as i64));
        let (px1, py1) = (x1.min(rect.x1 as i64 - 1), y1.min(rect.y1 as i64 - 1));
        if px0 > px1 || py0 > py1 {
            return None;
        }
        let sign = area.signum();
        let edges = [Edge::new(&a, &b, sign, ctx), Edge::new(&b, &c, sign, ctx), Edge::new(&c, &a, sign, ctx)];
        let f = |v: &Vertex| (v.x as f32 / SUB as f32, v.y as f32 / SUB as f32);
        let points = [f(&a), f(&b), f(&c)];
        let z = DepthPlane::new(&points, [a.z, b.z, c.z]);
        let mut z_offsets = [0.0f64; 8];
        for (k, &(ox, oy)) in ctx.offsets.iter().enumerate() {
            z_offsets[k] = z.dx * (ox as f64 / SUB as f64) + z.dy * (oy as f64 / SUB as f64);
        }
        let z_spread = z_offsets[..ctx.samples].iter().fold(0.0f64, |m, o| m.max(o.abs())) + 1e-6;
        Some(Triangle { edges, z, z_offsets, z_spread, points, corners: tri, px0, py0, px1, py1 })
    }

    /// False when no sample of the pixels px0..=px1, py0..=py1 can be inside (one edge rejects them all).
    fn may_cover(&self, px0: i64, py0: i64, px1: i64, py1: i64) -> bool {
        self.edges.iter().all(|e| {
            e.at(px0, py0) + (e.step_x * (px1 - px0)).max(0) + (e.step_y * (py1 - py0)).max(0) + e.max_offset >= 0
        })
    }

    /// The nearest depth the triangle can have at any sample of the pixels px0..=px1, py0..=py1 (a plane's
    /// minimum over a rectangle is at a corner), lowered a little so f32 rounding can't make it optimistic.
    fn min_depth(&self, px0: i64, py0: i64, px1: i64, py1: i64, samples: usize) -> f64 {
        let z = self.z.at(px0 as f64 + 0.5, py0 as f64 + 0.5)
            + (self.z.dx * (px1 - px0) as f64).min(0.0)
            + (self.z.dy * (py1 - py0) as f64).min(0.0)
            + self.z_offsets[..samples].iter().copied().fold(f64::MAX, f64::min);
        z - 1e-6
    }

    /// Which samples of the pixel (edge values at its centre in `e`) are inside.
    #[inline]
    fn coverage(&self, e: &[i64; 3], samples: usize) -> u32 {
        let full = (1u32 << samples) - 1;
        let mut all_in = true;
        for k in 0..3 {
            if e[k] + self.edges[k].max_offset < 0 {
                return 0;
            }
            all_in &= e[k] + self.edges[k].min_offset >= 0;
        }
        if all_in {
            return full;
        }
        let mut mask = 0;
        for s in 0..samples {
            if (0..3).all(|k| e[k] + self.edges[k].offsets[s] >= 0) {
                mask |= 1 << s;
            }
        }
        mask
    }
}

/// Texture coordinates and colour over a triangle, and how its texture is filtered; set up on the first
/// pixel that needs shading.
struct Shading {
    u: Plane,
    v: Plane,
    r: Plane,
    g: Plane,
    b: Plane,
    filter: Filter,
}

impl Shading {
    fn new(q: &Quad, t: &Triangle) -> Shading {
        let [i, j, k] = t.corners;
        let uv = [q.uv(i), q.uv(j), q.uv(k)];
        let c = |ch: usize| [q.rgb[i][ch], q.rgb[j][ch], q.rgb[k][ch]].map(|v| v as f32 / 255.0);
        let u = Plane::new(&t.points, [uv[0][0], uv[1][0], uv[2][0]]);
        let v = Plane::new(&t.points, [uv[0][1], uv[1][1], uv[2][1]]);
        let filter = Filter::new(q.grid, u.dx, v.dx, u.dy, v.dy);
        Shading { u, v, r: Plane::new(&t.points, c(0)), g: Plane::new(&t.points, c(1)), b: Plane::new(&t.points, c(2)), filter }
    }
}

/// One tile's samples: depth and RGBA (premultiplied by coverage, like the GPU's framebuffer).
struct TileBuf {
    depth: Vec<f32>,
    color: Vec<[u8; 4]>,
    /// an upper bound of the sample depths in each 8x8 block, and each pixel's farthest sample depth
    block_max: Vec<f32>,
    pixel_max: Vec<f32>,
    height: usize,
    /// pre-pass scratch: nearest corner depth, face index, projected corners
    order: Vec<(f32, u32, [Vertex; 4])>,
    width: usize,
    x0: usize,
    y0: usize,
}

impl TileBuf {
    fn new(samples: usize) -> TileBuf {
        let blocks = (TILE / BLOCK as usize) * (TILE / BLOCK as usize);
        TileBuf {
            depth: vec![1.0; TILE * TILE * samples],
            color: vec![[0; 4]; TILE * TILE * samples],
            block_max: vec![1.0; blocks],
            pixel_max: vec![1.0; TILE * TILE],
            height: TILE,
            order: Vec::new(),
            width: TILE,
            x0: 0,
            y0: 0,
        }
    }

    fn clear(&mut self, rect: &Rect, samples: usize) {
        self.width = rect.x1 - rect.x0;
        self.height = rect.y1 - rect.y0;
        self.x0 = rect.x0;
        self.y0 = rect.y0;
        let n = (rect.x1 - rect.x0) * (rect.y1 - rect.y0) * samples;
        self.depth[..n].fill(1.0);
        self.color[..n].fill([0; 4]);
        self.block_max.fill(1.0);
        self.pixel_max.fill(1.0);
    }

    /// Index of pixel x, y (picture coordinates) in the tile.
    #[inline]
    fn pixel(&self, x: usize, y: usize) -> usize {
        (y - self.y0) * self.width + (x - self.x0)
    }

    #[inline]
    fn update_pixel_max(&mut self, pixel: usize, samples: usize) {
        let base = pixel * samples;
        self.pixel_max[pixel] = self.depth[base..base + samples].iter().copied().fold(0.0f32, f32::max);
    }

    /// Upper bound of the depths in the blocks touching pixels x0..=x1, y0..=y1.
    fn region_max(&self, x0: usize, y0: usize, x1: usize, y1: usize) -> f32 {
        let (per_row, b) = (TILE / BLOCK as usize, BLOCK as usize);
        let mut m = 0.0f32;
        for by in (y0 - self.y0) / b..=(y1 - self.y0) / b {
            for bx in (x0 - self.x0) / b..=(x1 - self.x0) / b {
                m = m.max(self.block_max[by * per_row + bx]);
            }
        }
        m
    }

    /// The farthest depth in the block holding pixel x, y (picture coordinates).
    #[inline]
    fn block_max(&self, x: usize, y: usize) -> f32 {
        let per_row = TILE / BLOCK as usize;
        self.block_max[(y - self.y0) / BLOCK as usize * per_row + (x - self.x0) / BLOCK as usize]
    }

    /// Recomputes the farthest depth of the block holding pixel x, y from its pixels.
    fn refresh_block_max(&mut self, x: usize, y: usize) {
        let b = BLOCK as usize;
        let (bx, by) = ((x - self.x0) / b * b, (y - self.y0) / b * b);
        let mut m = 0.0f32;
        for py in by..(by + b).min(self.height) {
            let row = py * self.width;
            for px in bx..(bx + b).min(self.width) {
                m = m.max(self.pixel_max[row + px]);
            }
        }
        let per_row = TILE / b;
        self.block_max[by / b * per_row + bx / b] = m;
    }


    #[inline]
    fn index(&self, px: usize, py: usize, samples: usize) -> usize {
        ((py - self.y0) * self.width + (px - self.x0)) * samples
    }

    /// Averages each pixel's samples and writes the tile into the picture.
    fn resolve(&self, rect: &Rect, width: usize, out: &OutPtr, samples: usize) {
        for py in rect.y0..rect.y1 {
            for px in rect.x0..rect.x1 {
                let base = self.index(px, py, samples);
                let mut sum = [0u32; 4];
                for c in &self.color[base..base + samples] {
                    for ch in 0..4 {
                        sum[ch] += c[ch] as u32;
                    }
                }
                let n = samples as u32;
                let mut p = sum.map(|v| ((v + n / 2) / n) as u8);
                let a = p[3] as u32;
                if a > 0 && a < 255 {
                    // blending onto the clear background darkens edges; undo that
                    for ch in 0..3 {
                        p[ch] = (p[ch] as u32 * 255 / a).min(255) as u8;
                    }
                }
                let i = (py * width + px) * 4;
                // SAFETY: each tile writes only its own pixels, inside the picture
                unsafe { std::ptr::copy_nonoverlapping(p.as_ptr(), out.0.add(i), 4) };
            }
        }
    }
}
