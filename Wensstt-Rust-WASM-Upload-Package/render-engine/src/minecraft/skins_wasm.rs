//! Browser build: player-head skins are omitted unless supplied by the host.
use std::sync::Arc;
use crate::minecraft::assets::Image;
use crate::schematic::nbt::Compound;
pub struct Skins;
impl Skins {
    pub fn new(_: std::path::PathBuf) -> Arc<Skins> { Arc::new(Skins) }
    pub fn prefetch(&self, _: &[String]) {}
    pub fn skin(&self, _: &str) -> Option<Arc<Image>> { None }
}
pub fn profile_key(_: &Compound) -> Option<String> { None }
