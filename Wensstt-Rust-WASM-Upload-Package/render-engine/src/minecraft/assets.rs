//! Minecraft's textures, block models and blockstates, read straight out of the official client jar.
//! The jar is downloaded from Mojang once and kept in `cache/minecraft/<version>/client.jar`.

#[cfg(not(target_arch = "wasm32"))]
use std::fs::File;
use std::io::{Cursor, Read};
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::sync::Mutex;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
use sha1::{Digest, Sha1};
use zip::ZipArchive;

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

/// A picture as ARGB pixels (alpha in the top byte), like Java's `BufferedImage.getRGB`.
#[derive(Clone)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub argb: Vec<u32>,
}

impl Image {
    pub fn new(width: usize, height: usize) -> Image {
        Image { width, height, argb: vec![0; width * height] }
    }

    pub fn get(&self, x: usize, y: usize) -> u32 {
        self.argb[y * self.width + x]
    }

    pub fn set(&mut self, x: usize, y: usize, c: u32) {
        self.argb[y * self.width + x] = c;
    }
}

pub struct Assets {
    jar: Mutex<ZipArchive<Cursor<Vec<u8>>>>,
}

impl Assets {
    /// Opens the cached client jar for native builds.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(version: &str, cache_dir: &Path) -> Result<Assets, String> {
        let jar_path = cache_dir.join("minecraft").join(version).join("client.jar");
        if !jar_path.exists() { download(version, &jar_path)?; }
        let data = std::fs::read(&jar_path).map_err(|e| format!("Could not open {}: {e}", jar_path.display()))?;
        Self::from_bytes(data)
    }

    /// Opens a Minecraft client JAR supplied by the browser (WASM) or another host.
    pub fn from_bytes(data: Vec<u8>) -> Result<Assets, String> {
        let jar = ZipArchive::new(Cursor::new(data)).map_err(|e| format!("Could not read Minecraft client JAR: {e}"))?;
        Ok(Assets { jar: Mutex::new(jar) })
    }

    /// Turns "minecraft:block/stone" or "block/stone" into ("minecraft", "block/stone").
    fn split(id: &str) -> (&str, &str) {
        id.split_once(':').unwrap_or(("minecraft", id))
    }

    /// The raw bytes of a file in the jar, or `None` if it doesn't exist.
    pub fn file(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        let mut jar = self.jar.lock().unwrap();
        let mut entry = match jar.by_name(path) {
            Ok(e) => e,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(e) => return Err(format!("{path}: {e}")),
        };
        let mut out = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut out).map_err(|e| format!("{path}: {e}"))?;
        Ok(Some(out))
    }

    /// Reads `assets/<ns>/<folder>/<path>.json`, or `None` if it doesn't exist.
    pub fn json(&self, folder: &str, id: &str) -> Result<Option<serde_json::Value>, String> {
        let (ns, path) = Self::split(id);
        let name = format!("assets/{ns}/{folder}/{path}.json");
        match self.file(&name)? {
            Some(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|e| format!("{name}: {e}")),
            None => Ok(None),
        }
    }

    /// Reads a texture such as "block/stone", or `None` if it doesn't exist.
    pub fn texture(&self, id: &str) -> Result<Option<Image>, String> {
        let (ns, path) = Self::split(id);
        let name = format!("assets/{ns}/textures/{path}.png");
        match self.file(&name)? {
            Some(bytes) => read_png(&bytes).map(Some).map_err(|e| format!("{name}: {e}")),
            None => Ok(None),
        }
    }
}

/// Reads a PNG as ARGB. Grey values are used as they are stored (the game does the same), and palette
/// and tRNS transparency become alpha.
pub fn read_png(bytes: &[u8]) -> Result<Image, String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; reader.output_buffer_size().ok_or("PNG too large")?];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (info.width as usize, info.height as usize);
    let sixteen = info.bit_depth == png::BitDepth::Sixteen;
    let channels = info.color_type.samples();
    let line = info.line_size;
    let mut img = Image::new(w, h);
    for y in 0..h {
        let row = &buf[y * line..];
        for x in 0..w {
            let sample = |c: usize| -> u32 {
                if sixteen {
                    let i = (x * channels + c) * 2;
                    let v = u16::from_be_bytes([row[i], row[i + 1]]) as u32;
                    v * 255 / 65535
                } else {
                    row[x * channels + c] as u32
                }
            };
            let argb = match info.color_type {
                png::ColorType::Grayscale => 0xFF00_0000 | sample(0) * 0x01_01_01,
                png::ColorType::GrayscaleAlpha => sample(1) << 24 | sample(0) * 0x01_01_01,
                png::ColorType::Rgb => 0xFF00_0000 | sample(0) << 16 | sample(1) << 8 | sample(2),
                png::ColorType::Rgba => sample(3) << 24 | sample(0) << 16 | sample(1) << 8 | sample(2),
                png::ColorType::Indexed => return Err("palette PNG was not expanded".into()),
            };
            img.set(x, y, argb);
        }
    }
    Ok(img)
}

#[cfg(not(target_arch = "wasm32"))]
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .build()
        .into()
}

#[cfg(not(target_arch = "wasm32"))]
fn get_json(agent: &ureq::Agent, url: &str) -> Result<serde_json::Value, String> {
    let mut res = agent.get(url).call().map_err(|e| format!("Request to {url} failed ({e})"))?;
    let body = res.body_mut().read_to_vec().map_err(|e| format!("Request to {url} failed ({e})"))?;
    serde_json::from_slice(&body).map_err(|e| format!("Request to {url} failed ({e})"))
}

#[cfg(not(target_arch = "wasm32"))]
fn download(version: &str, target: &Path) -> Result<(), String> {
    let agent = agent();
    println!("Downloading Minecraft {version} textures and models from Mojang (first run only)...");
    let manifest = get_json(&agent, MANIFEST)?;
    let version_url = manifest["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| v["id"].as_str() == Some(version))
        .and_then(|v| v["url"].as_str());
    let Some(version_url) = version_url else {
        let latest = manifest["latest"]["release"].as_str().unwrap_or("?");
        return Err(format!(
            "Minecraft version \"{version}\" was not found at Mojang. Set minecraft_version in .env to a real version (latest release is {latest})."
        ));
    };
    let client = &get_json(&agent, version_url)?["downloads"]["client"];
    let (url, sha1) = (client["url"].as_str().unwrap_or(""), client["sha1"].as_str().unwrap_or(""));

    let mut res = agent.get(url).call().map_err(|e| format!("Downloading the Minecraft client failed ({e})"))?;
    let data = res
        .body_mut()
        .with_config()
        .limit(1 << 30)
        .read_to_vec()
        .map_err(|e| format!("Downloading the Minecraft client failed ({e})"))?;
    let actual: String = Sha1::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    if !actual.eq_ignore_ascii_case(sha1) {
        return Err("The downloaded Minecraft client was damaged (checksum mismatch). Try again.".into());
    }
    let dir = target.parent().unwrap();
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join("client.jar.part");
    std::fs::write(&tmp, &data).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, target).map_err(|e| e.to_string())?;
    println!("Minecraft {version} assets saved to {}", target.display());
    Ok(())
}
