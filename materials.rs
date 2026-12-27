//! The items needed to build a schematic, like Litematica's material list: crops count as their seeds,
//! wall signs as signs, double slabs as two slabs, the top halves of doors and tall plants not at all.

use std::collections::HashMap;

use crate::minecraft::assets::Assets;
use crate::schematic::{BlockState, Schematic};

/// One line of the list: item id ("oak_planks"), its English name and how many are needed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub count: i64,
}

/// Blocks that can't be placed from an item, or are left behind by something else.
const NONE: &[&str] = &[
    "air", "cave_air", "void_air", "structure_void", "moving_piston", "piston_head", "nether_portal", "end_portal",
    "end_gateway", "fire", "soul_fire", "frosted_ice",
];

/// Blocks placed with a different item than their own name.
const ITEM: &[(&str, &str)] = &[
    ("water", "water_bucket"), ("lava", "lava_bucket"), ("bubble_column", "water_bucket"),
    ("powder_snow", "powder_snow_bucket"),
    ("redstone_wire", "redstone"), ("tripwire", "string"),
    ("wheat", "wheat_seeds"), ("carrots", "carrot"), ("potatoes", "potato"),
    ("beetroots", "beetroot_seeds"), ("cocoa", "cocoa_beans"), ("sweet_berry_bush", "sweet_berries"),
    ("melon_stem", "melon_seeds"), ("attached_melon_stem", "melon_seeds"),
    ("pumpkin_stem", "pumpkin_seeds"), ("attached_pumpkin_stem", "pumpkin_seeds"),
    ("torchflower_crop", "torchflower_seeds"), ("pitcher_crop", "pitcher_pod"),
    ("cave_vines", "glow_berries"), ("cave_vines_plant", "glow_berries"),
    ("weeping_vines_plant", "weeping_vines"), ("twisting_vines_plant", "twisting_vines"),
    ("kelp_plant", "kelp"), ("tall_seagrass", "seagrass"), ("bamboo_sapling", "bamboo"),
    ("big_dripleaf_stem", "big_dripleaf"), ("farmland", "dirt"), ("dirt_path", "dirt"),
    ("water_cauldron", "cauldron"), ("lava_cauldron", "cauldron"), ("powder_snow_cauldron", "cauldron"),
    ("azalea_bush", "azalea"), ("flowering_azalea_bush", "flowering_azalea"),
];

/// Block properties that say how many items one block holds (three candles, four sea pickles...).
const AMOUNT: &[&str] = &["candles", "pickles", "eggs", "layers", "flower_amount", "segment_amount"];

pub struct Materials {
    /// Minecraft's English names by translation key; empty if they couldn't be read.
    lang: HashMap<String, String>,
}

impl Materials {
    pub fn new(assets: &Assets) -> Materials {
        let lang = match assets.json("lang", "minecraft:en_us") {
            Ok(Some(serde_json::Value::Object(map))) => map
                .into_iter()
                .filter_map(|(k, v)| match v {
                    serde_json::Value::String(s) => Some((k, s)),
                    serde_json::Value::Number(n) => Some((k, n.to_string())),
                    serde_json::Value::Bool(b) => Some((k, b.to_string())),
                    _ => None,
                })
                .collect(),
            other => {
                let why = match other {
                    Err(e) => e,
                    _ => "en_us.json is missing".into(),
                };
                eprintln!("Could not read Minecraft's English names, using block ids instead: {why}");
                HashMap::new()
            }
        };
        Materials { lang }
    }

    /// All items the schematic needs, in no particular order.
    pub fn list(&self, s: &Schematic) -> Vec<Entry> {
        let per_state = s.palette_counts();
        let mut counts: HashMap<String, i64> = HashMap::new();
        for (i, &blocks) in per_state.iter().enumerate().skip(1) {
            if blocks > 0 {
                items(&s.palette[i], |item, n| *counts.entry(item.to_string()).or_insert(0) += blocks as i64 * n as i64);
            }
        }
        counts.into_iter().map(|(id, count)| Entry { name: self.name(&id), id, count }).collect()
    }

    /// English name from the game ("Oak Planks"), or one made from the id if the game has none.
    pub fn name(&self, id: &str) -> String {
        for key in [format!("block.minecraft.{id}"), format!("item.minecraft.{id}")] {
            if let Some(n) = self.lang.get(&key) {
                return n.clone();
            }
        }
        let mut out = String::new();
        for word in id.split('_').filter(|w| !w.is_empty()) {
            if !out.is_empty() {
                out.push(' ');
            }
            let mut chars = word.chars();
            let first = chars.next().unwrap();
            out.extend(first.to_uppercase());
            out.push_str(chars.as_str());
        }
        out
    }
}

fn item_for(path: &str) -> Option<&'static str> {
    ITEM.iter().find(|(block, _)| *block == path).map(|(_, item)| *item)
}

/// The items one block is built from, with how many of each.
fn items(state: &BlockState, mut out: impl FnMut(&str, i32)) {
    let path = state.path();
    if NONE.contains(&path) || state.get("half") == Some("upper") || state.get("part") == Some("head") {
        return;
    }
    // fluids only count where there is a source; the flowing part comes by itself
    if (path == "water" || path == "lava") && state.get("level") != Some("0") {
        return;
    }
    if let Some(plant) = path.strip_prefix("potted_") {
        out("flower_pot", 1);
        out(item_for(plant).unwrap_or(plant), 1);
        return;
    }
    if path.ends_with("candle_cake") {
        out("cake", 1);
        out(&path[..path.len() - "_cake".len()], 1);
        return;
    }
    // wall torches, signs, banners, heads, coral fans
    let item = match item_for(path) {
        Some(i) => i.to_string(),
        None if path.contains("wall_") => path.replace("wall_", ""),
        None => path.to_string(),
    };
    let mut n: i32 = if state.get("type") == Some("double") { 2 } else { 1 };
    for p in AMOUNT {
        n = n.wrapping_mul(parse_int(state.get(p), 1).max(1));
    }
    out(&item, n);
}

/// Java's `Integer.parseInt` with a default for missing or bad values.
pub fn parse_int(s: Option<&str>, def: i32) -> i32 {
    s.and_then(|s| s.parse().ok()).unwrap_or(def)
}
