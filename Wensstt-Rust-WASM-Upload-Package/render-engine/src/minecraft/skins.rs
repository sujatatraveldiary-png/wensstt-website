//! Skins for player heads. A head saves its owner's profile; the skin picture comes from Mojang's skin
//! server and is kept in `cache/skins`, so each skin is only downloaded once.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};

use crate::minecraft::assets::{Image, read_png};
use crate::schematic::nbt::{Compound, Tag};

const MAX_BYTES: u64 = 1 << 20;

pub struct Skins {
    folder: PathBuf,
    agent: ureq::Agent,
    /// profile key -> skin hash ("" when the profile has no skin)
    hashes: Mutex<HashMap<String, String>>,
    images: Mutex<HashMap<String, Option<Arc<Image>>>>,
}

impl Skins {
    pub fn new(folder: PathBuf) -> Arc<Skins> {
        let agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(5)))
            .timeout_global(Some(Duration::from_secs(10)))
            .max_redirects(0)
            .http_status_as_error(false)
            .build()
            .into();
        Arc::new(Skins { folder, agent, hashes: Mutex::new(HashMap::new()), images: Mutex::new(HashMap::new()) })
    }

    /// Fetches the skins of many heads in parallel, giving up after about 20 seconds.
    pub fn prefetch(self: &Arc<Self>, keys: &[String]) {
        let mut todo: Vec<String> = Vec::new();
        {
            let images = self.images.lock().unwrap();
            for k in keys {
                if !images.contains_key(k) && !todo.contains(k) {
                    todo.push(k.clone());
                }
            }
        }
        if todo.is_empty() {
            return;
        }
        let total = todo.len();
        let queue = Arc::new(Mutex::new(todo));
        let (done_tx, done_rx) = mpsc::channel();
        for _ in 0..total.min(8) {
            let (skins, queue, done) = (self.clone(), queue.clone(), done_tx.clone());
            std::thread::Builder::new()
                .name("skin-download".into())
                .spawn(move || {
                    while let Some(k) = queue.lock().unwrap().pop() {
                        skins.skin(&k);
                        let _ = done.send(());
                    }
                })
                .ok();
        }
        // slow or failed downloads just show the default skin; they keep going in the background
        let deadline = Instant::now() + Duration::from_secs(20);
        for _ in 0..total {
            let left = deadline.saturating_duration_since(Instant::now());
            if done_rx.recv_timeout(left).is_err() {
                break;
            }
        }
    }

    /// The skin for a profile key as a 64x64 picture, or `None` to use the default skin.
    pub fn skin(&self, key: &str) -> Option<Arc<Image>> {
        if let Some(cached) = self.images.lock().unwrap().get(key) {
            return cached.clone();
        }
        let img = match self.hash(key).and_then(|h| if h.is_empty() { Ok(None) } else { self.load(&h) }) {
            Ok(img) => img.map(Arc::new),
            Err(e) => {
                eprintln!("Could not get the skin for a player head ({key}): {e}");
                None
            }
        };
        self.images.lock().unwrap().insert(key.to_string(), img.clone());
        img
    }

    fn hash(&self, key: &str) -> Result<String, String> {
        if let Some(h) = key.strip_prefix("hash:") {
            return Ok(h.to_string());
        }
        if let Some(known) = self.hashes.lock().unwrap().get(key) {
            return Ok(known.clone());
        }
        let mut id = None;
        if let Some(i) = key.strip_prefix("id:") {
            id = Some(i.to_string());
        } else if let Some(name) = key.strip_prefix("name:") {
            if let Some(o) = self.get_json(&format!("https://api.mojang.com/users/profiles/minecraft/{name}"))? {
                id = o["id"].as_str().map(str::to_lowercase);
            }
        }
        let mut hash = String::new();
        if let Some(id) = id.filter(|i| is_uuid(i))
            && let Some(profile) = self.get_json(&format!("https://sessionserver.mojang.com/session/minecraft/profile/{id}"))?
        {
            for prop in profile["properties"].as_array().into_iter().flatten() {
                if prop["name"].as_str() == Some("textures")
                    && let Some(h) = prop["value"].as_str().and_then(hash_from_textures)
                {
                    hash = h;
                }
            }
        }
        self.hashes.lock().unwrap().insert(key.to_string(), hash.clone());
        Ok(hash)
    }

    fn load(&self, hash: &str) -> Result<Option<Image>, String> {
        let file = self.folder.join(format!("{}.png", hash.to_lowercase()));
        let data = if file.exists() {
            std::fs::read(&file).map_err(|e| e.to_string())?
        } else {
            let Some(data) = self.get(&format!("https://textures.minecraft.net/texture/{hash}"))? else { return Ok(None) };
            std::fs::create_dir_all(&self.folder).map_err(|e| e.to_string())?;
            let part = self.folder.join(format!("{}.part", hash.to_lowercase()));
            std::fs::write(&part, &data).map_err(|e| e.to_string())?;
            std::fs::rename(&part, &file).map_err(|e| e.to_string())?;
            data
        };
        Ok(read_png(&data).ok().and_then(normalize))
    }

    fn get_json(&self, url: &str) -> Result<Option<serde_json::Value>, String> {
        Ok(self.get(url)?.and_then(|d| serde_json::from_slice::<serde_json::Value>(&d).ok()).filter(|v| v.is_object()))
    }

    /// Body of a successful GET, or `None`. Responses over 1 MB are refused.
    fn get(&self, url: &str) -> Result<Option<Vec<u8>>, String> {
        let mut res = self.agent.get(url).call().map_err(|e| e.to_string())?;
        if res.status() != 200 {
            return Ok(None);
        }
        Ok(res.body_mut().with_config().limit(MAX_BYTES).read_to_vec().ok())
    }
}

/// Describes whose skin a player head shows, from its saved data: "hash:..." when the skin is saved in the
/// head, "id:..." or "name:..." when only the owner is known. `None` for heads without an owner (Steve).
pub fn profile_key(nbt: &Compound) -> Option<String> {
    let profile = if nbt.get("profile").is_some() { nbt.get("profile") } else { nbt.get("SkullOwner") }; // SkullOwner: before 1.20.5
    let p = match profile? {
        Tag::String(name) => return is_name(name).then(|| format!("name:{}", name.to_lowercase())),
        Tag::Compound(p) => p,
        _ => return None,
    };

    let mut textures = None;
    let props = if p.get("properties").is_some() { p.get("properties") } else { p.get("Properties") };
    match props {
        Some(Tag::List(list)) => {
            for o in list {
                if let Tag::Compound(m) = o
                    && matches!(m.get("name"), Some(Tag::String(n)) if n == "textures")
                    && let Some(Tag::String(v)) = m.get("value")
                {
                    textures = Some(v.clone());
                }
            }
        }
        Some(Tag::Compound(m)) => {
            if let Some(Tag::List(list)) = m.get("textures") {
                match list.first() {
                    Some(Tag::String(v)) => textures = Some(v.clone()),
                    Some(Tag::Compound(e)) => {
                        let v = if e.get("Value").is_some() { e.get("Value") } else { e.get("value") };
                        if let Some(Tag::String(s)) = v {
                            textures = Some(s.clone());
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    if let Some(hash) = textures.as_deref().and_then(hash_from_textures) {
        return Some(format!("hash:{hash}"));
    }

    let id = if p.get("id").is_some() { p.get("id") } else { p.get("Id") };
    match id {
        Some(Tag::IntArray(a)) if a.len() == 4 => {
            return Some(format!("id:{:08x}{:08x}{:08x}{:08x}", a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32));
        }
        Some(Tag::String(s)) => {
            let s = s.replace('-', "").to_lowercase();
            if is_uuid(&s) {
                return Some(format!("id:{s}"));
            }
        }
        _ => {}
    }
    let name = if p.get("name").is_some() { p.get("name") } else { p.get("Name") };
    match name {
        Some(Tag::String(s)) if is_name(s) => Some(format!("name:{}", s.to_lowercase())),
        _ => None,
    }
}

fn is_name(s: &str) -> bool {
    (1..=16).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn is_uuid(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Skin hash from a profile's base64 "textures" value.
fn hash_from_textures(base64: &str) -> Option<String> {
    let engine = GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
    );
    let json = String::from_utf8_lossy(&engine.decode(base64.trim()).ok()?).into_owned();
    let v: serde_json::Value = serde_json::from_str(&json).ok()?;
    let url = v["textures"]["SKIN"]["url"].as_str()?;
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let hash = rest.strip_prefix("textures.minecraft.net/texture/")?;
    ((16..=128).contains(&hash.len()) && hash.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hash.to_string())
}

/// Brings a skin to the 64x64 layout the game uses: old 64x32 skins get an empty bottom half, and the
/// face is always opaque. Like the game, an old skin whose hat layer has no see-through pixels gets no hat.
fn normalize(src: Image) -> Option<Image> {
    if src.width != 64 || (src.height != 64 && src.height != 32) {
        return None;
    }
    let legacy = src.height == 32;
    let mut img = Image::new(64, 64);
    for y in 0..src.height {
        for x in 0..64 {
            img.set(x, y, src.get(x, y));
        }
    }
    if legacy {
        let see_through = (0..32).any(|y| (32..64).any(|x| img.get(x, y) >> 24 < 128));
        if !see_through {
            for y in 0..32 {
                for x in 32..64 {
                    img.set(x, y, img.get(x, y) & 0xFFFFFF);
                }
            }
        }
    }
    for y in 0..16 {
        for x in 0..32 {
            img.set(x, y, img.get(x, y) | 0xFF000000);
        }
    }
    Some(img)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compound(pairs: Vec<(&str, Tag)>) -> Compound {
        let mut c = Compound::default();
        for (k, v) in pairs {
            c.put(k.to_string(), v);
        }
        c
    }

    #[test]
    fn profile_keys() {
        // a name saved as a plain string (old heads)
        let old = compound(vec![("SkullOwner", Tag::String("Notch".into()))]);
        assert_eq!(profile_key(&old).as_deref(), Some("name:notch"));
        assert_eq!(profile_key(&compound(vec![("SkullOwner", Tag::String("not a name!".into()))])), None);

        // an id as four ints, printed like Java's %08x (negative ints as two's complement)
        let id = compound(vec![("profile", Tag::Compound(compound(vec![("id", Tag::IntArray(vec![1, -1, 0x1234, 0]))])))]);
        assert_eq!(profile_key(&id).as_deref(), Some("id:00000001ffffffff0000123400000000"));

        // a skin hash inside the base64 textures property wins over the id and name
        let json = r#"{"textures":{"SKIN":{"url":"http://textures.minecraft.net/texture/abcdef0123456789abcdef"}}}"#;
        let value = base64::engine::general_purpose::STANDARD_NO_PAD.encode(json);
        let props = Tag::List(vec![Tag::Compound(compound(vec![
            ("name", Tag::String("textures".into())),
            ("value", Tag::String(value)),
        ]))]);
        let hashed = compound(vec![(
            "profile",
            Tag::Compound(compound(vec![("name", Tag::String("Steve".into())), ("properties", props)])),
        )]);
        assert_eq!(profile_key(&hashed).as_deref(), Some("hash:abcdef0123456789abcdef"));

        // nothing usable: Steve
        assert_eq!(profile_key(&compound(vec![])), None);
    }
}
