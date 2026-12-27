//! Colours the game mixes into grey textures (grass, leaves, water, redstone...), using plains-biome values.

use crate::minecraft::materials::parse_int;
use crate::schematic::BlockState;

pub const WATER: u32 = 0x3F76E4;
const GRASS: u32 = 0x91BD59;
const FOLIAGE: u32 = 0x77AB2F;
const DRY_FOLIAGE: u32 = 0xA0773F;

pub fn color(state: &BlockState, _tint_index: i32) -> u32 {
    let p = state.path();
    match p {
        "birch_leaves" => return 0x80A755,
        "spruce_leaves" => return 0x619961,
        "mangrove_leaves" => return 0x8DB127,
        // already coloured, the game leaves them as they are
        "cherry_leaves" | "pale_oak_leaves" => return 0xFFFFFF,
        "lily_pad" => return 0x208030,
        "water" | "water_cauldron" | "bubble_column" => return WATER,
        "leaf_litter" => return DRY_FOLIAGE,
        "redstone_wire" => return redstone(parse_int(state.get("power"), 0)),
        "melon_stem" | "pumpkin_stem" => {
            let age = parse_int(state.get("age"), 0);
            return ((age * 32) << 16 | (255 - age * 8) << 8 | age * 4) as u32;
        }
        "attached_melon_stem" | "attached_pumpkin_stem" => return 0xE0C71C,
        _ => {}
    }
    if p.ends_with("leaves") || p == "vine" {
        return FOLIAGE;
    }
    GRASS
}

fn redstone(power: i32) -> u32 {
    let f = power as f32 / 15.0;
    let r = f * 0.6 + if power > 0 { 0.4 } else { 0.3 };
    let g = (f * f * 0.7 - 0.5).clamp(0.0, 1.0);
    let b = (f * f * 0.6 - 0.7).clamp(0.0, 1.0);
    // Java's (int) cast truncates (and saturates) like `as i32`
    (((r * 255.0) as i32) << 16 | ((g * 255.0) as i32) << 8 | (b * 255.0) as i32) as u32
}
