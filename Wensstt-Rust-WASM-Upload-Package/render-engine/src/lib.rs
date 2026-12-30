#![cfg(target_arch = "wasm32")]

mod mesh;
mod minecraft;
mod picture;
mod raster;
mod schematic;

use std::io::Cursor;
use std::sync::Arc;
use wasm_bindgen::prelude::*;
use web_time::Instant;

use minecraft::{
    assets::Assets,
    block_entities::BlockEntities,
    models::BlockModels,
    skins::Skins,
    textures::{Kind, Textures, SIZE},
};
use mesh::{Mesh, Mesher, Quad};

pub fn ms(since: Instant) -> u128 {
    since.elapsed().as_millis()
}

/// Parse the schematic, load the Minecraft client assets, and build the real baked block mesh.
fn build_mesh(
    schematic_bytes: &[u8],
    client_jar_bytes: &[u8],
) -> Result<(schematic::Schematic, Arc<Textures>, Mesh), JsValue> {
    let schematic = schematic::Schematic::read(
        Cursor::new(schematic_bytes),
        16_000_000,
    )
    .map_err(|e| JsValue::from_str(&e.to_string()))?;

    let assets = Arc::new(
        Assets::from_bytes(client_jar_bytes.to_vec())
            .map_err(|e| JsValue::from_str(&e))?
    );

    let textures = Arc::new(Textures::new(assets.clone()));
    let models = Arc::new(BlockModels::new(assets.clone(), textures.clone()));
    let skins = Skins::new(std::path::PathBuf::new());
    let entities = Arc::new(BlockEntities::new(
        assets,
        textures.clone(),
        skins,
    ));

    let mesh = Mesher::new(models, entities).build(&schematic);
    Ok((schematic, textures, mesh))
}

#[derive(serde::Serialize)]
struct QuadExport {
    p: [f32; 12],
    uv: [f32; 8],
    layer: u16,
    grid: u8,
    flags: u8,
    rgb: [u8; 12],
}

impl From<&Quad> for QuadExport {
    fn from(q: &Quad) -> Self {
        Self {
            p: std::array::from_fn(|i| q.pos[i / 3][i % 3]),
            uv: std::array::from_fn(|i| {
                let v = q.uv(i / 2);
                v[i % 2]
            }),
            layer: q.layer,
            grid: q.grid,
            flags: q.flags,
            rgb: std::array::from_fn(|i| q.rgb[i / 3][i % 3]),
        }
    }
}

fn write_quad_array(out: &mut Vec<u8>, quads: &[Quad]) -> Result<(), JsValue> {
    out.push(b'[');
    for (index, quad) in quads.iter().enumerate() {
        if index != 0 { out.push(b','); }
        serde_json::to_writer(&mut *out, &QuadExport::from(quad))
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
    }
    out.push(b']');
    Ok(())
}

/// Existing textured PNG renderer. Kept for compatibility with the current site.
#[wasm_bindgen]
pub fn render_litematic(
    schematic_bytes: &[u8],
    client_jar_bytes: &[u8],
    rotation: i32,
    image_size: u32,
) -> Result<Vec<u8>, JsValue> {
    console_error_panic_hook::set_once();

    if !matches!(rotation, 0 | 90 | 180 | 270) {
        return Err(JsValue::from_str("Rotation must be 0, 90, 180 or 270."));
    }
    if image_size < 128 || image_size > 2048 {
        return Err(JsValue::from_str("Image size must be between 128 and 2048."));
    }

    let (_schematic, textures, mesh) = build_mesh(schematic_bytes, client_jar_bytes)?;
    let (picture, _) = raster::render(
        &mesh,
        &textures.snapshot(),
        rotation,
        image_size,
        &raster::Options::default(),
    )
    .ok_or_else(|| JsValue::from_str("Rendering was cancelled."))?;

    picture::encode_png(&picture, png::Compression::Fast)
        .map_err(|e| JsValue::from_str(&e))
}

/// Existing lightweight schematic inspection API. Kept for compatibility.
#[wasm_bindgen]
pub fn inspect_litematic(
    schematic_bytes: &[u8],
) -> Result<String, JsValue> {
    console_error_panic_hook::set_once();

    let schematic = schematic::Schematic::read(
        Cursor::new(schematic_bytes),
        16_000_000,
    )
    .map_err(|e| JsValue::from_str(&e.to_string()))?;

    let palette: Vec<String> = schematic.palette
        .iter()
        .map(|block| block.to_string())
        .collect();

    let data = serde_json::json!({
        "width": schematic.size_x,
        "height": schematic.size_y,
        "depth": schematic.size_z,
        "palette": palette,
        "blocks": schematic.blocks(),
        "blockCount": schematic.block_count()
    });

    serde_json::to_string(&data)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Export the actual Minecraft model mesh and the exact texture pixels used by the Rust renderer.
/// The browser viewer turns these baked quads into textured Three.js geometry.
#[wasm_bindgen]
pub fn export_litematic(
    schematic_bytes: &[u8],
    client_jar_bytes: &[u8],
) -> Result<String, JsValue> {
    console_error_panic_hook::set_once();

    let (schematic, textures, mesh) = build_mesh(schematic_bytes, client_jar_bytes)?;

    let layers = textures.snapshot();
    let mut output = Vec::with_capacity(
        mesh.quads().saturating_mul(190)
            .saturating_add(layers.len().saturating_mul(SIZE * SIZE * 4))
            .saturating_add(512)
    );

    // Stream quads directly into the output. Building a serde_json::Value
    // for every face duplicated the entire mesh in WASM memory.
    output.extend_from_slice(b"{\"width\":");
    serde_json::to_writer(&mut output, &schematic.size_x).map_err(|e| JsValue::from_str(&e.to_string()))?;
    output.extend_from_slice(b",\"height\":");
    serde_json::to_writer(&mut output, &schematic.size_y).map_err(|e| JsValue::from_str(&e.to_string()))?;
    output.extend_from_slice(b",\"depth\":");
    serde_json::to_writer(&mut output, &schematic.size_z).map_err(|e| JsValue::from_str(&e.to_string()))?;
    output.extend_from_slice(b",\"blockCount\":");
    serde_json::to_writer(&mut output, &schematic.block_count()).map_err(|e| JsValue::from_str(&e.to_string()))?;
    output.extend_from_slice(b",\"meshSize\":");
    serde_json::to_writer(&mut output, &mesh.size).map_err(|e| JsValue::from_str(&e.to_string()))?;
    output.extend_from_slice(b",\"opaque\":");
    write_quad_array(&mut output, &mesh.opaque)?;
    output.extend_from_slice(b",\"translucent\":");
    write_quad_array(&mut output, &mesh.translucent)?;
    output.extend_from_slice(b",\"textures\":[");
    for (index, layer) in layers.iter().enumerate() {
        if index != 0 { output.push(b','); }
        let kind = match layer.kind {
            Kind::Opaque => "opaque",
            Kind::Cutout => "cutout",
            Kind::Translucent => "translucent",
        };
        serde_json::to_writer(&mut output, &serde_json::json!({
            "kind": kind,
            "grid": layer.grid,
            "rgba": &layer.pixels[..SIZE * SIZE * 4]
        })).map_err(|e| JsValue::from_str(&e.to_string()))?;
    }
    output.extend_from_slice(b"]}");
    String::from_utf8(output).map_err(|e| JsValue::from_str(&e.to_string()))
}
