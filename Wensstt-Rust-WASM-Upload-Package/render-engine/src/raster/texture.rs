//! Texture sampling as the fragment shader in `GpuRenderer.java` does it. Zoomed in, the "sharp" path keeps
//! the texture's own pixels crisp and blends only across a one-screen-pixel seam between them. Zoomed out,
//! the "blurred" path does what the GPU's sampler did: trilinear mipmapping plus anisotropic filtering
//! (several taps along the longer axis of the pixel's footprint).
//!
//! Projection is orthographic, so texture derivatives are constant over a triangle: everything that depends
//! only on them (the path, the mip level, the taps) is worked out once per triangle in `Filter::new`.

use crate::minecraft::textures::{LEVELS, Layer, SIZE};

pub type Rgba = [f32; 4];

/// The most taps along the footprint's long axis, as the GPU was set up (16x anisotropic filtering).
const MAX_ANISOTROPY: f32 = 16.0;
/// Added to the mip level. The GPU's pictures are a little softer than the textbook formula gives; half a
/// level brought the per-pixel difference to the Java renders down the most (tried 0 to 1 in quarters).
const LOD_BIAS: f32 = 0.5;

/// How one triangle samples its texture.
pub enum Filter {
    /// `fw` is the screen-pixel footprint in the texture's own pixels (`fwidth` of uv times the grid).
    Sharp { grid: [i32; 2], fw: [f32; 2] },
    Blurred { level0: usize, level1: usize, blend: f32, taps: usize, step: [f32; 2] },
}

impl Filter {
    /// `grid` is the layer's packed pixel grid; derivatives are of uv (0..1) per screen pixel.
    pub fn new(grid: u8, dudx: f32, dvdx: f32, dudy: f32, dvdy: f32) -> Filter {
        let grid = [1i32 << (grid % 7), 1i32 << (grid / 7)];
        let fw = [
            (dudx * grid[0] as f32).abs() + (dudy * grid[0] as f32).abs(),
            (dvdx * grid[1] as f32).abs() + (dvdy * grid[1] as f32).abs(),
        ];
        if fw[0].max(fw[1]) < 1.0 {
            return Filter::Sharp { grid, fw };
        }
        // level-of-detail and anisotropy from the footprint in level-0 texels (EXT_texture_filter_anisotropic)
        let s = SIZE as f32;
        let px = ((dudx * s).powi(2) + (dvdx * s).powi(2)).sqrt();
        let py = ((dudy * s).powi(2) + (dvdy * s).powi(2)).sqrt();
        let (pmax, pmin) = (px.max(py), px.min(py));
        let ratio = if pmin <= 0.0 { MAX_ANISOTROPY } else { (pmax / pmin).min(MAX_ANISOTROPY) }.max(1.0);
        let taps = ratio.ceil();
        let lod = ((pmax / taps).log2() + LOD_BIAS).clamp(0.0, (LEVELS - 1) as f32);
        let level0 = lod.floor() as usize;
        let level1 = (level0 + 1).min(LEVELS - 1);
        let axis = if px >= py { [dudx, dvdx] } else { [dudy, dvdy] };
        Filter::Blurred { level0, level1, blend: lod - level0 as f32, taps: taps as usize, step: [axis[0] / taps, axis[1] / taps] }
    }

    pub fn sample(&self, layer: &Layer, u: f32, v: f32) -> Rgba {
        self.sample_n::<4>(layer, u, v)
    }

    /// Only the alpha of `sample`, computed with exactly the same steps (for alpha to coverage).
    pub fn sample_alpha(&self, layer: &Layer, u: f32, v: f32) -> f32 {
        self.sample_n::<1>(layer, u, v)[0]
    }

    /// `N` = 4 for RGBA, 1 for alpha only.
    #[inline]
    fn sample_n<const N: usize>(&self, layer: &Layer, u: f32, v: f32) -> [f32; N] {
        match *self {
            Filter::Sharp { grid, fw } => sharp::<N>(layer, grid, fw, u, v),
            Filter::Blurred { level0, level1, blend, taps, step } => {
                let mut sum = [0.0f32; N];
                // taps spread evenly over the footprint's long axis, centred on the pixel
                let start = -(taps as f32 - 1.0) / 2.0;
                for i in 0..taps {
                    let k = start + i as f32;
                    let (tu, tv) = (u + step[0] * k, v + step[1] * k);
                    let a = bilinear::<N>(layer, level0, tu, tv);
                    let c = if blend > 0.0 { mix(a, bilinear::<N>(layer, level1, tu, tv), blend) } else { a };
                    for j in 0..N {
                        sum[j] += c[j];
                    }
                }
                let n = taps as f32;
                sum.map(|v| v / n)
            }
        }
    }
}

#[inline]
fn mix<const N: usize>(a: [f32; N], b: [f32; N], t: f32) -> [f32; N] {
    std::array::from_fn(|j| a[j] * (1.0 - t) + b[j] * t)
}

/// RGBA (N = 4) or alpha (N = 1) of the texel at byte offset `i`, as 0..1.
#[inline]
fn fetch<const N: usize>(pixels: &[u8], i: usize) -> [f32; N] {
    const K: f32 = 1.0 / 255.0;
    let first = if N == 1 { 3 } else { 0 };
    std::array::from_fn(|j| pixels[i + first + j] as f32 * K)
}

/// One of the texture's own pixels (wrapping), read from the enlarged level 0 like `texelFetch` did.
/// Grids are powers of two, so wrapping is a bit mask.
#[inline]
fn grid_texel<const N: usize>(layer: &Layer, grid: [i32; 2], cx: i32, cy: i32) -> [f32; N] {
    let x = (cx & (grid[0] - 1)) * (SIZE as i32 / grid[0]);
    let y = (cy & (grid[1] - 1)) * (SIZE as i32 / grid[1]);
    fetch::<N>(&layer.pixels, (y as usize * SIZE + x as usize) * 4)
}

/// Zoomed in: every texture pixel covers several screen pixels. Blend only across the
/// one-screen-pixel-wide seam between texture pixels: crisp, but without jagged edges.
#[inline]
fn sharp<const N: usize>(layer: &Layer, grid: [i32; 2], fw: [f32; 2], u: f32, v: f32) -> [f32; N] {
    let (qx, qy) = (u * grid[0] as f32 - 0.5, v * grid[1] as f32 - 0.5);
    let (cx, cy) = (qx.floor(), qy.floor());
    let fx = ((qx - cx - 0.5) / fw[0].max(1e-4) + 0.5).clamp(0.0, 1.0);
    let fy = ((qy - cy - 0.5) / fw[1].max(1e-4) + 0.5).clamp(0.0, 1.0);
    let (cx, cy) = (cx as i32, cy as i32);
    let top = mix(grid_texel::<N>(layer, grid, cx, cy), grid_texel::<N>(layer, grid, cx + 1, cy), fx);
    let bottom = mix(grid_texel::<N>(layer, grid, cx, cy + 1), grid_texel::<N>(layer, grid, cx + 1, cy + 1), fx);
    mix(top, bottom, fy)
}

/// Bilinear filtering of one mip level, wrapping at the edges (GL_REPEAT; sizes are powers of two).
#[inline]
fn bilinear<const N: usize>(layer: &Layer, level: usize, u: f32, v: f32) -> [f32; N] {
    let size = SIZE >> level;
    let pixels = &layer.pixels[Layer::LEVEL_OFFSETS[level]..];
    let (s, t) = (u * size as f32 - 0.5, v * size as f32 - 0.5);
    let (x0, y0) = (s.floor(), t.floor());
    let (fx, fy) = (s - x0, t - y0);
    let mask = size as i32 - 1;
    let (xa, ya) = (x0 as i32, y0 as i32);
    let (xa, xb, ya, yb) = ((xa & mask) as usize, ((xa + 1) & mask) as usize, (ya & mask) as usize, ((ya + 1) & mask) as usize);
    let at = |x: usize, y: usize| fetch::<N>(pixels, (y * size + x) * 4);
    mix(mix(at(xa, ya), at(xb, ya), fx), mix(at(xa, yb), at(xb, yb), fx), fy)
}
