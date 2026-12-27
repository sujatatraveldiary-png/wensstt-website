//! Every texture the renderer uses, stored as equal-sized layers. Block textures (16x16) are enlarged with
//! each pixel becoming a 4x4 square; block entity textures (chests, banners, heads...) are up to 64x64 and
//! keep their own pixels. Each layer remembers its original pixel grid so the renderer can keep pixel edges
//! crisp and smooth at any zoom level.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::minecraft::assets::{Assets, Image};

pub const SIZE: usize = 64;
/// Mipmap levels per layer: 64, 32, 16, 8, 4, 2, 1.
pub const LEVELS: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Opaque,
    Cutout,
    Translucent,
}

/// One texture with all its mipmap levels.
pub struct Layer {
    /// RGBA bytes of every level, largest first: level `l` is `(SIZE >> l)^2 * 4` bytes at `level_offset(l)`.
    pub pixels: Box<[u8]>,
    pub kind: Kind,
    /// Original pixel grid, packed as `log2(width) + 7 * log2(height)`.
    pub grid: u8,
}

impl Layer {
    /// Byte offset of each mip level in `pixels` (the last entry is the total size).
    pub const LEVEL_OFFSETS: [usize; LEVELS + 1] = {
        let mut o = [0; LEVELS + 1];
        let mut l = 1;
        while l <= LEVELS {
            o[l] = o[l - 1] + (SIZE >> (l - 1)) * (SIZE >> (l - 1)) * 4;
            l += 1;
        }
        o
    };

    pub fn level_offset(level: usize) -> usize {
        Self::LEVEL_OFFSETS[level]
    }

}

pub struct Textures {
    assets: Arc<Assets>,
    inner: Mutex<Inner>,
}

struct Inner {
    ids: HashMap<String, u16>,
    layers: Vec<Arc<Layer>>,
}

impl Textures {
    pub fn new(assets: Arc<Assets>) -> Textures {
        let t = Textures { assets, inner: Mutex::new(Inner { ids: HashMap::new(), layers: Vec::new() }) };
        t.inner.lock().unwrap().add("missing", &missing());
        t
    }

    /// Layer number for a texture id like "minecraft:block/stone". Unknown textures get the purple/black
    /// "missing" one (layer 0).
    pub fn layer(&self, id: &str) -> u16 {
        let id = if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") };
        let mut inner = self.inner.lock().unwrap();
        if let Some(&layer) = inner.ids.get(&id) {
            return layer;
        }
        match self.assets.texture(&id) {
            Ok(Some(img)) => inner.add(&id, &img),
            _ => {
                inner.ids.insert(id, 0);
                0
            }
        }
    }

    /// Layer number for a picture made or downloaded by the bot (player skins, the end portal), added on first use.
    pub fn layer_with(&self, id: &str, img: impl FnOnce() -> Image) -> u16 {
        let mut inner = self.inner.lock().unwrap();
        match inner.ids.get(id) {
            Some(&layer) => layer,
            None => inner.add(id, &img()),
        }
    }

    /// True if the texture exists in the Minecraft files (or was added by the bot).
    pub fn exists(&self, id: &str) -> bool {
        self.layer(id) != 0
    }

    pub fn kind(&self, layer: u16) -> Kind {
        self.inner.lock().unwrap().layers[layer as usize].kind
    }

    pub fn grid(&self, layer: u16) -> u8 {
        self.inner.lock().unwrap().layers[layer as usize].grid
    }

    /// Every layer loaded so far, for the renderer (layers are never removed or changed once added).
    pub fn snapshot(&self) -> Vec<Arc<Layer>> {
        self.inner.lock().unwrap().layers.clone()
    }

    /// Texture ids and their layers, for the reference checks.
    pub fn ids(&self) -> HashMap<String, u16> {
        self.inner.lock().unwrap().ids.clone()
    }
}

impl Inner {
    fn add(&mut self, id: &str, img: &Image) -> u16 {
        let (w, mut h) = (img.width, img.height);
        // animated textures are a vertical strip of square frames; use the first one
        if h > w && h % w == 0 {
            h = w;
        }
        let (gw, gh) = (grid(w), grid(h));
        let mut argb = resample(img, w, h, gw, gh);

        let (mut has_clear, mut has_partial) = (false, false);
        for &c in &argb {
            let a = c >> 24;
            if a == 0 {
                has_clear = true;
            } else if a < 250 {
                has_partial = true;
            }
        }
        bleed(&mut argb, gw, gh);

        // enlarge to SIZE x SIZE by repeating pixels, then build the smaller mipmap levels
        let mut pixels = vec![0u8; Layer::level_offset(LEVELS)];
        let (fx, fy) = (SIZE / gw, SIZE / gh);
        for y in 0..SIZE {
            for x in 0..SIZE {
                let c = argb[(y / fy) * gw + x / fx];
                let i = (y * SIZE + x) * 4;
                pixels[i..i + 4].copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8]);
            }
        }
        for l in 1..LEVELS {
            let (src, dst) = pixels.split_at_mut(Layer::level_offset(l));
            halve(&src[Layer::level_offset(l - 1)..], &mut dst[..(SIZE >> l) * (SIZE >> l) * 4], SIZE >> (l - 1));
        }

        let layer = self.layers.len() as u16;
        self.layers.push(Arc::new(Layer {
            pixels: pixels.into_boxed_slice(),
            kind: if has_partial { Kind::Translucent } else if has_clear { Kind::Cutout } else { Kind::Opaque },
            grid: (log2(gw) + 7 * log2(gh)) as u8,
        }));
        self.ids.insert(id.to_string(), layer);
        layer
    }
}

/// Pixel grid a texture is stored at: a power of two, at most SIZE.
fn grid(n: usize) -> usize {
    if n == 0 { 1 } else { (1usize << (usize::BITS - 1 - n.leading_zeros())).clamp(1, SIZE) }
}

fn log2(n: usize) -> usize {
    (usize::BITS - 1 - n.leading_zeros()) as usize
}

/// Top-left w x h of the image as ARGB, shrunk to gw x gh by averaging when it is bigger.
fn resample(img: &Image, w: usize, h: usize, gw: usize, gh: usize) -> Vec<u32> {
    let src: Vec<u32> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| img.get(x, y)).collect();
    if w == gw && h == gh {
        return src;
    }
    let mut out = vec![0u32; gw * gh];
    for y in 0..gh {
        let y0 = y * h / gh;
        let y1 = (y0 + 1).max((y + 1) * h / gh);
        for x in 0..gw {
            let x0 = x * w / gw;
            let x1 = (x0 + 1).max((x + 1) * w / gw);
            let (mut r, mut g, mut b, mut a, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let c = src[yy * w + xx];
                    let ca = (c >> 24) as u64;
                    r += ((c >> 16) & 255) as u64 * ca;
                    g += ((c >> 8) & 255) as u64 * ca;
                    b += (c & 255) as u64 * ca;
                    a += ca;
                    n += 1;
                }
            }
            out[y * gw + x] =
                if a == 0 { 0 } else { ((a / n) << 24 | (r / a) << 16 | (g / a) << 8 | (b / a)) as u32 };
        }
    }
    out
}

/// Gives fully transparent pixels the colour of their visible neighbours. They stay invisible, but smooth
/// filtering near cut-out edges (leaves, flowers) then blends towards the right colour instead of black.
fn bleed(argb: &mut [u32], w: usize, h: usize) {
    let mut known: Vec<bool> = argb.iter().map(|&c| c >> 24 != 0).collect();
    let mut unknown = known.iter().filter(|&&k| !k).count();
    if unknown == 0 || unknown == argb.len() {
        return;
    }
    let mut next = argb.to_vec();
    let mut next_known = known.clone();
    let mut pass = 0;
    while pass < w.max(h) && unknown > 0 {
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if known[i] {
                    continue;
                }
                let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
                for dy in [-1i32, 0, 1] {
                    for dx in [-1i32, 0, 1] {
                        let j = ((y as i32 + dy + h as i32) as usize % h) * w + (x as i32 + dx + w as i32) as usize % w;
                        if !known[j] {
                            continue;
                        }
                        let c = argb[j];
                        r += (c >> 16) & 255;
                        g += (c >> 8) & 255;
                        b += c & 255;
                        n += 1;
                    }
                }
                if n > 0 {
                    next[i] = (r / n) << 16 | (g / n) << 8 | (b / n); // alpha stays 0
                    next_known[i] = true;
                    unknown -= 1;
                }
            }
        }
        argb.copy_from_slice(&next);
        known.copy_from_slice(&next_known);
        pass += 1;
    }
}

/// Next mipmap level: each 2x2 block averaged, with see-through pixels counting less towards the colour.
fn halve(src: &[u8], out: &mut [u8], size: usize) {
    let half = size / 2;
    for y in 0..half {
        for x in 0..half {
            let (mut r, mut g, mut b, mut a, mut pr, mut pg, mut pb) = (0u32, 0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
            for k in 0..4 {
                let i = ((y * 2 + (k >> 1)) * size + x * 2 + (k & 1)) * 4;
                let ca = src[i + 3] as u32;
                pr += src[i] as u32;
                pg += src[i + 1] as u32;
                pb += src[i + 2] as u32;
                r += src[i] as u32 * ca;
                g += src[i + 1] as u32 * ca;
                b += src[i + 2] as u32 * ca;
                a += ca;
            }
            let o = (y * half + x) * 4;
            if a > 0 {
                out[o..o + 3].copy_from_slice(&[(r / a) as u8, (g / a) as u8, (b / a) as u8]);
            } else {
                out[o..o + 3].copy_from_slice(&[(pr / 4) as u8, (pg / 4) as u8, (pb / 4) as u8]);
            }
            out[o + 3] = ((a + 2) / 4) as u8;
        }
    }
}

fn missing() -> Image {
    let mut img = Image::new(16, 16);
    for y in 0..16 {
        for x in 0..16 {
            img.set(x, y, if (x < 8) ^ (y < 8) { 0xFFF800F8 } else { 0xFF000000 });
        }
    }
    img
}
