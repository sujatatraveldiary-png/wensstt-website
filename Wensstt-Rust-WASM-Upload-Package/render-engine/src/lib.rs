#![cfg(target_arch = "wasm32")]
//! WebAssembly entry point for browser-side Litematica rendering.
mod mesh;
mod minecraft;
mod picture;
mod raster;
mod schematic;

use std::io::Cursor;
use std::sync::Arc;
use wasm_bindgen::prelude::*;
use std::time::Instant;

pub fn ms(since: Instant) -> u128 { since.elapsed().as_millis() }
use minecraft::{assets::Assets, block_entities::BlockEntities, models::BlockModels, skins::Skins, textures::Textures};
use mesh::Mesher;

/// Render a `.litematic` using the official Minecraft client JAR supplied by the browser.
/// Returns a PNG byte array. Player-head skins are omitted in the browser build.
#[wasm_bindgen]
pub fn render_litematic(schematic_bytes: &[u8], client_jar_bytes: &[u8], rotation: i32, image_size: u32) -> Result<Vec<u8>, JsValue> {console_error_panic_hook::set_once();
    if !matches!(rotation, 0 | 90 | 180 | 270) { return Err(JsValue::from_str("Rotation must be 0, 90, 180 or 270.")); }
    if image_size < 128 || image_size > 2048 { return Err(JsValue::from_str("Image size must be between 128 and 2048.")); }
    let schematic = schematic::Schematic::read(Cursor::new(schematic_bytes), 16_000_000)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    let assets = Arc::new(Assets::from_bytes(client_jar_bytes.to_vec()).map_err(|e| JsValue::from_str(&e))?);
    let textures = Arc::new(Textures::new(assets.clone()));
    let models = Arc::new(BlockModels::new(assets.clone(), textures.clone()));
    let skins = Skins::new(std::path::PathBuf::new());
    let entities = Arc::new(BlockEntities::new(assets, textures.clone(), skins));
    let mesh = Mesher::new(models, entities).build(&schematic);
    let (picture, _) = raster::render(&mesh, &textures.snapshot(), rotation, image_size, &raster::Options::default())
        .ok_or_else(|| JsValue::from_str("Rendering was cancelled."))?;
    picture::encode_png(&picture, png::Compression::Fast).map_err(|e| JsValue::from_str(&e))
}
