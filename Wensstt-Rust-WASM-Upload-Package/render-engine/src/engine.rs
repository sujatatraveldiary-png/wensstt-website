//! Loads Minecraft's assets once, then turns schematics into PNG pictures. The port of `RenderEngine.java`:
//! the same `[timing]` lines, a mesh cache so rotating doesn't rebuild the schematic, and pictures shrunk
//! until they fit Discord's upload limit.
//!
//! Renders run one at a time: each already uses every core (the rasterizer splits the picture into tiles),
//! so running two at once would only make both slower and use more memory.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use crate::mesh::{Mesh, Mesher};
use crate::minecraft::assets::Assets;
use crate::minecraft::block_entities::BlockEntities;
use crate::minecraft::materials::{Entry, Materials};
use crate::minecraft::models::BlockModels;
use crate::minecraft::skins::Skins;
use crate::minecraft::textures::Textures;
use crate::picture::encode_png;
use crate::raster::{self, Picture};
use crate::schematic::Schematic;
use crate::{info, ms, warn};

/// Discord refuses uploads over 10 MB; bigger pictures are scaled down until they fit with room to spare.
const MAX_PNG_BYTES: usize = 8 * 1024 * 1024;
/// Finished pictures kept for arrow clicks: all four sides of two big schematics (a 2048 px PNG is 4–5 MB).
const PICTURE_CACHE_BYTES: usize = 48 * 1024 * 1024;

pub struct Engine {
    inner: Arc<Inner>,
}

struct Inner {
    state: Mutex<State>,
    ready: Condvar,
    /// held while a picture is drawn, so renders run one after another
    render_lock: Mutex<()>,
    meshes: Mutex<Lru<String, Arc<Mesh>>>,
    /// pictures already drawn, for a click or ahead of one, by (key, rotation, image size)
    pictures: Mutex<Lru<(String, i32, u32), Arc<Vec<u8>>>>,
    /// set to stop the pre-render running now, when a real request comes in
    prerender_cancel: Mutex<Arc<AtomicBool>>,
}

enum State {
    Loading,
    Ready(Arc<Loaded>),
    Failed(String),
}

struct Loaded {
    textures: Arc<Textures>,
    mesher: Mesher,
    materials: Materials,
}

impl Engine {
    /// Starts loading Minecraft's assets in the background (downloading them first if needed).
    /// `mesh_cache_bytes` limits how much memory recently built meshes may keep.
    pub fn start(minecraft_version: &str, cache_folder: &Path, mesh_cache_bytes: usize) -> Engine {
        let inner = Arc::new(Inner {
            state: Mutex::new(State::Loading),
            ready: Condvar::new(),
            render_lock: Mutex::new(()),
            meshes: Mutex::new(Lru::new(mesh_cache_bytes)),
            pictures: Mutex::new(Lru::new(PICTURE_CACHE_BYTES)),
            prerender_cancel: Mutex::new(Arc::new(AtomicBool::new(false))),
        });
        let (version, cache) = (minecraft_version.to_string(), cache_folder.to_path_buf());
        let loader = inner.clone();
        std::thread::Builder::new()
            .name("engine-start".into())
            .spawn(move || {
                let state = match load(&version, &cache) {
                    Ok(l) => {
                        info!("Rendering on the CPU with {} thread(s)", rayon::current_num_threads());
                        State::Ready(Arc::new(l))
                    }
                    Err(e) => {
                        warn!("Renderer could not start: {e}");
                        State::Failed(e)
                    }
                };
                *loader.state.lock().unwrap() = state;
                loader.ready.notify_all();
            })
            .expect("start thread");
        Engine { inner }
    }

    /// Waits until the assets are loaded.
    fn loaded(&self) -> Result<Arc<Loaded>, String> {
        let mut state = self.inner.state.lock().unwrap();
        loop {
            match &*state {
                State::Loading => state = self.inner.ready.wait(state).unwrap(),
                State::Ready(l) => return Ok(l.clone()),
                State::Failed(e) => return Err(format!("The renderer could not start: {e}")),
            }
        }
    }

    pub fn wait_ready(&self) -> Result<(), String> {
        self.loaded().map(|_| ())
    }

    /// The items needed to build a schematic, once Minecraft's assets are loaded.
    pub fn materials(&self, schematic: &Schematic) -> Result<Vec<Entry>, String> {
        Ok(self.loaded()?.materials.list(schematic))
    }

    /// Renders a schematic seen from one of the four sides (rotation in degrees: 0, 90, 180, 270).
    /// `key` names the schematic for the mesh cache (the render id). Setting `cancel` stops the render,
    /// also while it waits for another one to finish.
    pub fn render_png(
        &self,
        key: &str,
        schematic: &Schematic,
        rotation: i32,
        image_size: u32,
        cancel: Option<Arc<AtomicBool>>,
    ) -> Result<Vec<u8>, String> {
        let start = Instant::now();
        let loaded = self.loaded()?;
        let picture_key = (key.to_string(), rotation, image_size);
        if let Some(png) = self.inner.pictures.lock().unwrap().get(&picture_key) {
            info!("[timing] render {key} @{rotation}: drawn before, total {} ms", ms(start));
            return Ok(png.to_vec());
        }
        // a real request goes first: stop any pre-render that is running
        self.inner.prerender_cancel.lock().unwrap().store(true, Ordering::Relaxed);
        let stopped = || "Rendering was stopped.".to_string();
        let _turn = self.inner.render_lock.lock().unwrap();
        if cancel.as_ref().is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err(stopped());
        }
        let t = Instant::now();
        let (mesh, note) = self.mesh(&loaded, key, Some(schematic));
        let mesh = mesh.expect("built from the schematic");
        let note = note.unwrap_or_else(|| format!("{} ms ({} quads)", ms(t), mesh.quads()));
        let png = self.draw(&loaded, key, &mesh, rotation, image_size, &note, start, cancel).ok_or_else(stopped)??;
        // kept, so turning back to this side later doesn't draw it again
        self.inner.pictures.lock().unwrap().put(picture_key, Arc::new(png.clone()), png.len());
        Ok(png)
    }

    /// Forgets the kept pictures, so a benchmark measures drawing them again.
    pub fn forget_pictures(&self) {
        self.inner.pictures.lock().unwrap().clear();
    }

    /// Draws more rotations in the background while nobody waits for a picture, so arrow clicks can be
    /// answered at once. Sides already drawn are skipped. Any later `render_png` call stops it. Uses the
    /// cached mesh; does nothing if the mesh is gone.
    pub fn prerender(&self, key: &str, rotations: Vec<i32>, image_size: u32) {
        let cancel = Arc::new(AtomicBool::new(false));
        *self.inner.prerender_cancel.lock().unwrap() = cancel.clone();
        let engine = Engine { inner: self.inner.clone() };
        let key = key.to_string();
        std::thread::Builder::new()
            .name("prerender".into())
            .spawn(move || {
                let Ok(loaded) = engine.loaded() else { return };
                for rotation in rotations {
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    if engine.inner.pictures.lock().unwrap().contains(&(key.clone(), rotation, image_size)) {
                        continue;
                    }
                    let _turn = engine.inner.render_lock.lock().unwrap();
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    let (Some(mesh), _) = engine.mesh(&loaded, &key, None) else { return };
                    let start = Instant::now();
                    match engine.draw(&loaded, &format!("{key} (pre-render)"), &mesh, rotation, image_size, "cached", start, Some(cancel.clone())) {
                        Some(Ok(png)) => {
                            let mut cache = engine.inner.pictures.lock().unwrap();
                            let size = png.len();
                            cache.put((key.clone(), rotation, image_size), Arc::new(png), size);
                        }
                        Some(Err(e)) => warn!("Pre-render of {key} @{rotation} failed: {e}"),
                        None => return,
                    }
                }
            })
            .expect("start thread");
    }

    /// The cached mesh, or a new one built from the schematic. The note is "cached" for a cache hit.
    fn mesh(&self, loaded: &Loaded, key: &str, schematic: Option<&Schematic>) -> (Option<Arc<Mesh>>, Option<String>) {
        if let Some(m) = self.inner.meshes.lock().unwrap().get(&key.to_string()) {
            return (Some(m), Some("cached".into()));
        }
        let Some(s) = schematic else { return (None, None) };
        let mesh = Arc::new(loaded.mesher.build(s));
        let bytes = mesh.bytes();
        self.inner.meshes.lock().unwrap().put(key.to_string(), mesh.clone(), bytes);
        (Some(mesh), None)
    }

    /// Rasterizes, encodes and shrinks; `None` if cancelled.
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &self,
        loaded: &Loaded,
        key: &str,
        mesh: &Mesh,
        rotation: i32,
        image_size: u32,
        mesh_note: &str,
        start: Instant,
        cancel: Option<Arc<AtomicBool>>,
    ) -> Option<Result<Vec<u8>, String>> {
        let t = Instant::now();
        let layers = loaded.textures.snapshot();
        let textures_ms = ms(t);
        let opts = raster::Options { cancel, ..Default::default() };
        let (mut pic, timing) = raster::render(mesh, &layers, rotation, image_size, &opts)?;
        drop(layers);
        let raster_ms = ms(t);
        info!(
            "[timing] gpu {}x{}: textures {textures_ms} ms, sort {} ms, draw {} ms (CPU, {} threads, {} faces drawn)",
            pic.width,
            pic.height,
            timing.sort_ms,
            timing.setup_ms + timing.draw_ms,
            rayon::current_num_threads(),
            timing.quads_drawn
        );

        let t = Instant::now();
        let encode = |p: &Picture| encode_png(p, png::Compression::Fast);
        let mut png = match encode(&pic) {
            Ok(p) => p,
            Err(e) => return Some(Err(e)),
        };
        let mut passes = 1;
        while png.len() > MAX_PNG_BYTES && pic.width > 256 {
            pic = match scale(&pic, 0.8) {
                Ok(p) => p,
                Err(e) => return Some(Err(e)),
            };
            png = match encode(&pic) {
                Ok(p) => p,
                Err(e) => return Some(Err(e)),
            };
            passes += 1;
        }
        // "gpu" is the picture-drawing stage, named as in the Java version's lines so the numbers compare
        info!(
            "[timing] render {key} @{rotation}: mesh {mesh_note}, gpu {raster_ms} ms, png {} ms ({passes} {}, {} KB, {}x{}), total {} ms",
            ms(t),
            if passes == 1 { "pass" } else { "passes" },
            png.len() / 1024,
            pic.width,
            pic.height,
            ms(start)
        );
        Some(Ok(png))
    }
}

fn load(version: &str, cache: &Path) -> Result<Loaded, String> {
    let assets = Arc::new(Assets::load(version, cache)?);
    let textures = Arc::new(Textures::new(assets.clone()));
    let models = Arc::new(BlockModels::new(assets.clone(), textures.clone()));
    let materials = Materials::new(&assets);
    let skins = Skins::new(PathBuf::from(cache).join("skins"));
    let entities = Arc::new(BlockEntities::new(assets, textures.clone(), skins));
    Ok(Loaded { textures, mesher: Mesher::new(models, entities), materials })
}

/// Scales a picture by `factor` with a bicubic filter (alpha-weighted, so edges don't darken).
fn scale(p: &Picture, factor: f64) -> Result<Picture, String> {
    use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer, images::Image};
    let w = ((p.width as f64 * factor).round() as u32).max(1);
    let h = ((p.height as f64 * factor).round() as u32).max(1);
    let src = Image::from_vec_u8(p.width, p.height, p.rgba.clone(), PixelType::U8x4).map_err(|e| e.to_string())?;
    let mut dst = Image::new(w, h, PixelType::U8x4);
    let opts = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::CatmullRom));
    Resizer::new().resize(&src, &mut dst, &opts).map_err(|e| e.to_string())?;
    Ok(Picture { width: w, height: h, rgba: dst.into_vec() })
}

/// Least recently used entries are dropped once their sizes add up to more than the limit (the newest
/// entry is always kept, even if it alone is bigger).
struct Lru<K, V> {
    entries: Vec<(K, V, usize)>,
    limit: usize,
}

impl<K: PartialEq, V: Clone> Lru<K, V> {
    fn new(limit: usize) -> Self {
        Lru { entries: Vec::new(), limit }
    }

    fn get(&mut self, key: &K) -> Option<V> {
        let i = self.entries.iter().position(|(k, _, _)| k == key)?;
        let e = self.entries.remove(i);
        let v = e.1.clone();
        self.entries.push(e);
        Some(v)
    }

    fn contains(&self, key: &K) -> bool {
        self.entries.iter().any(|(k, _, _)| k == key)
    }

    fn clear(&mut self) {
        self.entries.clear();
    }

    fn put(&mut self, key: K, value: V, size: usize) {
        self.entries.retain(|(k, _, _)| *k != key);
        self.entries.push((key, value, size));
        while self.entries.len() > 1 && self.entries.iter().map(|e| e.2).sum::<usize>() > self.limit {
            self.entries.remove(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Lru;

    #[test]
    fn lru_drops_oldest_over_limit() {
        let mut l = Lru::new(10);
        l.put("a", 1, 4);
        l.put("b", 2, 4);
        assert_eq!(l.get(&"a"), Some(1)); // a is now the newest
        l.put("c", 3, 4); // 12 > 10: drop the oldest, b
        assert_eq!(l.get(&"b"), None);
        assert_eq!(l.get(&"a"), Some(1));
        l.put("big", 4, 50); // bigger than the limit alone: kept, everything else dropped
        assert_eq!(l.get(&"big"), Some(4));
        assert_eq!(l.get(&"a"), None);
    }
}
