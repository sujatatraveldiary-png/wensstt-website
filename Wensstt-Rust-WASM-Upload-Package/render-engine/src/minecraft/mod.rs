//! Minecraft data read from the official client jar: textures, block models, block entities, skins,
//! tints and material names.

pub mod assets;
pub mod block_entities;
pub mod direction;
pub mod materials;
pub mod models;
#[cfg(not(target_arch = "wasm32"))]
pub mod skins;
#[cfg(target_arch = "wasm32")]
#[path = "skins_wasm.rs"]
pub mod skins;
pub mod textures;
pub mod tints;
