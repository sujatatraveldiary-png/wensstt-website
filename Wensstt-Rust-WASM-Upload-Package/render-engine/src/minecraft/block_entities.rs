//! Blocks the game draws with code instead of block model files: chests, shulker boxes, heads, banners,
//! bells, decorated pots, conduits, enchanting table and lectern books, end portals and copper golem statues.
//! They are rebuilt the way Minecraft's entity models are made: boxes cut from a texture sheet, then moved,
//! turned and scaled exactly like the game's block entity renderers do. A port of `BlockEntities.java`
//! that keeps its mix of f32 and f64 maths, so the quads come out the same.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::minecraft::assets::{Assets, Image};
use crate::minecraft::direction::Direction;
use crate::minecraft::models::{Quad, corners, parse_int};
use crate::minecraft::skins::{self, Skins};
use crate::minecraft::textures::{Kind, Textures};
use crate::schematic::BlockState;
use crate::schematic::nbt::{Compound, Tag};

const PI: f32 = std::f32::consts::PI;

/// Dye colours used to tint banner layers.
const DYES: &[(&str, u32)] = &[
    ("white", 0xF9FFFE), ("orange", 0xF9801D), ("magenta", 0xC74EBD), ("light_blue", 0x3AB3DA),
    ("yellow", 0xFED83D), ("lime", 0x80C71F), ("pink", 0xF38BAA), ("gray", 0x474F52),
    ("light_gray", 0x9D9D97), ("cyan", 0x169C9C), ("purple", 0x8932B8), ("blue", 0x3C44AA),
    ("brown", 0x835432), ("green", 0x5E7C16), ("red", 0xB02E26), ("black", 0x1D1D21),
];
const DYE_BY_ID: [&str; 16] = [
    "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple",
    "blue", "brown", "green", "red", "black",
];

/// Banner pattern codes used before Minecraft 1.20.5.
const OLD_PATTERNS: &[(&str, &str)] = &[
    ("b", "base"), ("bl", "square_bottom_left"), ("br", "square_bottom_right"), ("tl", "square_top_left"),
    ("tr", "square_top_right"), ("bs", "stripe_bottom"), ("ts", "stripe_top"), ("ls", "stripe_left"),
    ("rs", "stripe_right"), ("cs", "stripe_center"), ("ms", "stripe_middle"), ("drs", "stripe_downright"),
    ("dls", "stripe_downleft"), ("ss", "small_stripes"), ("cr", "cross"), ("sc", "straight_cross"),
    ("bt", "triangle_bottom"), ("tt", "triangle_top"), ("bts", "triangles_bottom"), ("tts", "triangles_top"),
    ("ld", "diagonal_left"), ("rd", "diagonal_right"), ("lud", "diagonal_up_left"), ("rud", "diagonal_up_right"),
    ("mc", "circle"), ("mr", "rhombus"), ("vh", "half_vertical"), ("hh", "half_horizontal"),
    ("vhr", "half_vertical_right"), ("hhb", "half_horizontal_bottom"), ("bo", "border"), ("cbo", "curly_border"),
    ("gra", "gradient"), ("gru", "gradient_up"), ("bri", "bricks"), ("glb", "globe"), ("cre", "creeper"),
    ("sku", "skull"), ("flo", "flower"), ("moj", "mojang"), ("pig", "piglin"),
];

pub struct BlockEntities {
    assets: Arc<Assets>,
    textures: Arc<Textures>,
    skins: Arc<Skins>,
    cache: Mutex<HashMap<String, Arc<Vec<Quad>>>>,
    end_portal_layer: Mutex<Option<u16>>,
}

/// True for blocks drawn here (in addition to, or instead of, their block model).
pub fn draws(state: &BlockState) -> bool {
    if !state.name.starts_with("minecraft:") {
        return false;
    }
    let p = state.path();
    is_chest(p)
        || p.ends_with("shulker_box")
        || p.ends_with("_banner")
        || skull_type(p).is_some()
        || p == "bell"
        || p == "decorated_pot"
        || p == "conduit"
        || p == "enchanting_table"
        || (p == "lectern" && state.get("has_book") == Some("true"))
        || p == "end_portal"
        || p == "end_gateway"
        || p.ends_with("copper_golem_statue")
}

impl BlockEntities {
    pub fn new(assets: Arc<Assets>, textures: Arc<Textures>, skins: Arc<Skins>) -> BlockEntities {
        BlockEntities { assets, textures, skins, cache: Mutex::new(HashMap::new()), end_portal_layer: Mutex::new(None) }
    }

    /// Downloads the skins of the schematic's player heads in one go, before the blocks are drawn.
    pub fn prepare<'a>(&self, block_entity_tags: impl Iterator<Item = &'a Compound>) {
        let mut keys: Vec<String> = Vec::new();
        for tag in block_entity_tags {
            if let Some(k) = skins::profile_key(tag)
                && !keys.contains(&k)
            {
                keys.push(k);
            }
        }
        if !keys.is_empty() {
            self.skins.prefetch(&keys);
        }
    }

    /// Faces for one block, in block units (0..1, some shapes reach into neighbouring blocks like the game's do).
    pub fn quads(&self, state: &BlockState, nbt: Option<&Compound>) -> Arc<Vec<Quad>> {
        static EMPTY: Compound = Compound::EMPTY;
        let nbt = nbt.unwrap_or(&EMPTY);
        let key = format!("{state}{}", data_key(state.path(), nbt));
        if let Some(q) = self.cache.lock().unwrap().get(&key) {
            return q.clone();
        }
        let quads = Arc::new(self.build(state, nbt));
        self.cache.lock().unwrap().insert(key, quads.clone());
        quads
    }

    fn build(&self, s: &BlockState, nbt: &Compound) -> Vec<Quad> {
        let mut out = Vec::new();
        let p = s.path();
        if is_chest(p) {
            self.chest(&mut out, s);
        } else if p.ends_with("shulker_box") {
            self.shulker_box(&mut out, s);
        } else if p.ends_with("_banner") {
            self.banner(&mut out, s, nbt);
        } else if let Some(skull) = skull_type(p) {
            self.skull(&mut out, s, skull, nbt);
        } else if p == "bell" {
            self.bell(&mut out);
        } else if p == "decorated_pot" {
            self.decorated_pot(&mut out, s, nbt);
        } else if p == "conduit" {
            self.conduit(&mut out);
        } else if p == "enchanting_table" {
            self.enchanting_table_book(&mut out);
        } else if p == "lectern" {
            self.lectern_book(&mut out, s);
        } else if p == "end_portal" || p == "end_gateway" {
            self.end_portal(&mut out, p == "end_gateway");
        } else if p.ends_with("copper_golem_statue") {
            self.copper_golem_statue(&mut out, s);
        }
        out
    }

    // ------------------------------------------------------------------ chests

    fn chest(&self, out: &mut Vec<Quad>, s: &BlockState) {
        let p = s.path();
        let mut texture = match p {
            "ender_chest" => "ender".to_string(),
            "trapped_chest" => "trapped".to_string(),
            "chest" => "normal".to_string(),
            _ => {
                let age = p.replace("waxed_", "").replace("copper_chest", "").replace('_', "");
                if age.is_empty() { "copper".into() } else { format!("copper_{age}") }
            }
        };
        let ty = if p == "ender_chest" { "single" } else { s.get("type").unwrap_or("null") };
        let (bottom, lid, lock);
        match ty {
            "left" => {
                texture += "_left";
                bottom = Part::new().bx(0, 19, 0.0, 0.0, 1.0, 15.0, 10.0, 14.0);
                lid = Part::new().at(0.0, 9.0, 1.0).bx(0, 0, 0.0, 0.0, 0.0, 15.0, 5.0, 14.0);
                lock = Part::new().at(0.0, 9.0, 1.0).bx(0, 0, 0.0, -2.0, 14.0, 1.0, 4.0, 1.0);
            }
            "right" => {
                texture += "_right";
                bottom = Part::new().bx(0, 19, 1.0, 0.0, 1.0, 15.0, 10.0, 14.0);
                lid = Part::new().at(0.0, 9.0, 1.0).bx(0, 0, 1.0, 0.0, 0.0, 15.0, 5.0, 14.0);
                lock = Part::new().at(0.0, 9.0, 1.0).bx(0, 0, 15.0, -2.0, 14.0, 1.0, 4.0, 1.0);
            }
            _ => {
                bottom = Part::new().bx(0, 19, 1.0, 0.0, 1.0, 14.0, 10.0, 14.0);
                lid = Part::new().at(0.0, 9.0, 1.0).bx(0, 0, 1.0, 0.0, 0.0, 14.0, 5.0, 14.0);
                lock = Part::new().at(0.0, 9.0, 1.0).bx(0, 0, 7.0, -2.0, 14.0, 2.0, 4.0, 1.0);
            }
        }
        let t = self.tex(&format!("entity/chest/{texture}"), 64, 64, Mode::Solid);
        let pose = Pose::new().translate(0.5, 0.5, 0.5).rot_y(-y_rot(facing(s, Direction::North))).translate(-0.5, -0.5, -0.5);
        self.draw(out, &lid, &pose, &t);
        self.draw(out, &lock, &pose, &t);
        self.draw(out, &bottom, &pose, &t);
    }

    // ------------------------------------------------------------------ shulker boxes

    fn shulker_box(&self, out: &mut Vec<Quad>, s: &BlockState) {
        let p = s.path();
        let color = if p == "shulker_box" { String::new() } else { format!("_{}", &p[..p.len() - "_shulker_box".len()]) };
        let t = self.tex(&format!("entity/shulker/shulker{color}"), 64, 64, Mode::Cutout);
        let facing = s.get("facing").and_then(Direction::by_name);
        let mut pose = Pose::new().translate(0.5, 0.5, 0.5).scale(0.9995, 0.9995, 0.9995);
        pose = match facing.unwrap_or(Direction::Up) {
            Direction::Down => pose.rot_x(PI as f64),
            Direction::North => pose.rot_x((PI / 2.0) as f64).rot_z(PI as f64),
            Direction::South => pose.rot_x((PI / 2.0) as f64),
            Direction::West => pose.rot_x((PI / 2.0) as f64).rot_z((PI / 2.0) as f64),
            Direction::East => pose.rot_x((PI / 2.0) as f64).rot_z((-PI / 2.0) as f64),
            Direction::Up => pose,
        };
        let pose = pose.scale(1.0, -1.0, -1.0).translate(0.0, -1.0, 0.0);
        self.draw(out, &Part::new().at(0.0, 24.0, 0.0).bx(0, 0, -8.0, -16.0, -8.0, 16.0, 12.0, 16.0), &pose, &t); // lid
        self.draw(out, &Part::new().at(0.0, 24.0, 0.0).bx(0, 28, -8.0, -8.0, -8.0, 16.0, 8.0, 16.0), &pose, &t); // base
    }

    // ------------------------------------------------------------------ banners

    fn banner(&self, out: &mut Vec<Quad>, s: &BlockState, nbt: &Compound) {
        let p = s.path();
        let wall = p.ends_with("_wall_banner");
        let color = &p[..p.len() - if wall { "_wall_banner".len() } else { "_banner".len() }];
        let mut pose = Pose::new();
        if wall {
            pose = pose.translate(0.5, -1.0 / 6.0, 0.5).rot_y(-y_rot(facing(s, Direction::North))).translate(0.0, -0.3125, -0.4375);
        } else {
            pose = pose.translate(0.5, 0.5, 0.5).rot_y(-(parse_int(s.get("rotation"), 0) as f64 * 22.5).to_radians());
        }
        let pose = pose.scale(2.0 / 3.0, -2.0 / 3.0, -2.0 / 3.0);

        let wood = self.tex("entity/banner/banner_base", 64, 64, Mode::Solid);
        if !wall {
            self.draw(out, &Part::new().bx(44, 0, -1.0, -30.0, -1.0, 2.0, 42.0, 2.0), &pose, &wood); // pole
        }
        self.draw(out, &Part::new().bx(0, 42, -10.0, -32.0, -1.0, 20.0, 2.0, 2.0), &pose, &wood); // bar
        self.draw(out, &flag(0.0), &pose, &wood);

        // the cloth colour, then each pattern, as tinted see-through layers on the flag
        let mut layers = vec![("base".to_string(), color.to_string())];
        layers.extend(patterns(nbt));
        for (i, (pattern, dye)) in layers.iter().enumerate() {
            let dye = DYES.iter().find(|(name, _)| name == dye).map(|(_, c)| *c);
            let texture = format!("entity/banner/{pattern}");
            let Some(dye) = dye else { continue };
            if !self.textures.exists(&texture) {
                continue;
            }
            // each layer sits a hair above the one below so they never flicker against each other
            let t = self.tex_tinted(&texture, 64, 64, Mode::Translucent, dye);
            self.draw(out, &flag(0.01 * (i + 1) as f32), &pose, &t);
        }
    }

    // ------------------------------------------------------------------ heads

    fn skull(&self, out: &mut Vec<Quad>, s: &BlockState, ty: &str, nbt: &Compound) {
        let mut pose = Pose::new();
        let turn: f64;
        if s.path().contains("_wall_") {
            // wall heads sit against the wall behind them, facing away from it
            let f = facing(s, Direction::North);
            pose = pose.translate(0.5 - f.dx() as f64 * 0.25, 0.25, 0.5 - f.dz() as f64 * 0.25);
            turn = y_rot(f.opposite());
        } else {
            pose = pose.translate(0.5, 0.0, 0.5);
            turn = (parse_int(s.get("rotation"), 0) as f64 * 22.5).to_radians();
        }
        let pose = pose.scale(-1.0, -1.0, 1.0);
        let y_rot = turn as f32;

        match ty {
            "dragon" => {
                let t = self.tex("entity/enderdragon/dragon", 256, 256, Mode::Cutout);
                let head = Part::new()
                    .at(0.0, -7.986666 * 0.75, 0.0)
                    .rot(0.0, y_rot, 0.0)
                    .scale(0.75)
                    .bx(176, 44, -6.0, -1.0, -24.0, 12.0, 5.0, 16.0) // upper lip
                    .bx(112, 30, -8.0, -8.0, -10.0, 16.0, 16.0, 16.0) // upper head
                    .bx_full(0, 0, -5.0, -12.0, -4.0, 2.0, 4.0, 6.0, 0.0, true, None) // scale
                    .bx_full(112, 0, -5.0, -3.0, -22.0, 2.0, 2.0, 4.0, 0.0, true, None) // nostril
                    .bx(0, 0, 3.0, -12.0, -4.0, 2.0, 4.0, 6.0) // scale
                    .bx(112, 0, 3.0, -3.0, -22.0, 2.0, 2.0, 4.0) // nostril
                    .add(Part::new().at(0.0, 4.0, -8.0).rot(0.2, 0.0, 0.0).bx(176, 65, -6.0, 0.0, -16.0, 12.0, 4.0, 16.0)); // jaw
                self.draw(out, &head, &pose, &t);
            }
            "piglin" => {
                let t = self.tex("entity/piglin/piglin", 64, 64, Mode::Cutout);
                let head = Part::new()
                    .rot(0.0, y_rot, 0.0)
                    .bx(0, 0, -5.0, -8.0, -4.0, 10.0, 8.0, 8.0)
                    .bx(31, 1, -2.0, -4.0, -5.0, 4.0, 4.0, 1.0)
                    .bx(2, 4, 2.0, -2.0, -5.0, 1.0, 2.0, 1.0)
                    .bx(2, 0, -3.0, -2.0, -5.0, 1.0, 2.0, 1.0)
                    .add(Part::new().at(4.5, -6.0, 0.0).rot(0.0, 0.0, -0.7).bx(51, 6, 0.0, 0.0, -2.0, 1.0, 5.0, 4.0)) // left ear
                    .add(Part::new().at(-4.5, -6.0, 0.0).rot(0.0, 0.0, 0.7).bx(39, 6, -1.0, 0.0, -2.0, 1.0, 5.0, 4.0)); // right ear
                self.draw(out, &head, &pose, &t);
            }
            _ => {
                let humanoid = ty == "zombie" || ty == "player";
                let t = match ty {
                    "player" => self.skin(nbt),
                    "zombie" => self.tex("entity/zombie/zombie", 64, 64, Mode::Cutout),
                    "creeper" => self.tex("entity/creeper/creeper", 64, 32, Mode::Cutout),
                    _ => self.tex(&format!("entity/skeleton/{ty}"), 64, 32, Mode::Cutout),
                };
                let mut head = Part::new().rot(0.0, y_rot, 0.0).bx(0, 0, -4.0, -8.0, -4.0, 8.0, 8.0, 8.0);
                if humanoid {
                    head = head.add(Part::new().bx_full(32, 0, -4.0, -8.0, -4.0, 8.0, 8.0, 8.0, 0.25, false, None)); // hat layer
                }
                self.draw(out, &head, &pose, &t);
            }
        }
    }

    /// The skin saved in a player head, or Steve's.
    fn skin(&self, nbt: &Compound) -> Tex {
        let key = skins::profile_key(nbt);
        let img = key.as_deref().and_then(|k| self.skins.skin(k));
        match (key, img) {
            (Some(key), Some(img)) => {
                let layer = self.textures.layer_with(&format!("skin:{key}"), || (*img).clone());
                Tex { layer, grid: self.textures.grid(layer), width: 64.0, height: 64.0, mode: Mode::Cutout, tint: 0xFFFFFF }
            }
            _ => self.tex("entity/player/wide/steve", 64, 64, Mode::Cutout),
        }
    }

    // ------------------------------------------------------------------ bells, pots, conduits, books

    fn bell(&self, out: &mut Vec<Quad>) {
        let body = Part::new()
            .at(8.0, 12.0, 8.0)
            .bx(0, 0, -3.0, -6.0, -3.0, 6.0, 7.0, 6.0)
            .add(Part::new().at(-8.0, -12.0, -8.0).bx(0, 13, 4.0, 4.0, 4.0, 8.0, 2.0, 8.0));
        let t = self.tex("entity/bell/bell_body", 32, 32, Mode::Solid);
        self.draw(out, &body, &Pose::new(), &t);
    }

    fn decorated_pot(&self, out: &mut Vec<Quad>, s: &BlockState, nbt: &Compound) {
        let pose = Pose::new()
            .translate(0.5, 0.0, 0.5)
            .rot_y(PI as f64 - y_rot(facing(s, Direction::North)))
            .translate(-0.5, 0.0, -0.5);
        let base = self.tex("entity/decorated_pot/decorated_pot_base", 32, 32, Mode::Solid);
        let neck = Part::new()
            .at(0.0, 37.0, 16.0)
            .rot(PI, 0.0, 0.0)
            .bx_full(0, 0, 4.0, 17.0, 4.0, 8.0, 3.0, 8.0, -0.1, false, None)
            .bx_full(0, 5, 5.0, 20.0, 5.0, 6.0, 1.0, 6.0, 0.2, false, None);
        self.draw(out, &neck, &pose, &base);
        self.draw(out, &Part::new().at(1.0, 16.0, 1.0).bx(-14, 13, 0.0, 0.0, 0.0, 14.0, 0.0, 14.0), &pose, &base); // top
        self.draw(out, &Part::new().at(1.0, 0.0, 1.0).bx(-14, 13, 0.0, 0.0, 0.0, 14.0, 0.0, 14.0), &pose, &base); // bottom

        let sherds = sherds(nbt); // back, left, right, front
        let sides = [
            Part::new().at(15.0, 16.0, 1.0).rot(0.0, 0.0, PI),
            Part::new().at(1.0, 16.0, 1.0).rot(0.0, -PI / 2.0, PI),
            Part::new().at(15.0, 16.0, 15.0).rot(0.0, PI / 2.0, PI),
            Part::new().at(1.0, 16.0, 15.0).rot(PI, 0.0, 0.0),
        ];
        for (side, sherd) in sides.into_iter().zip(sherds) {
            let item = sherd.replace("minecraft:", "");
            let mut texture = "entity/decorated_pot/decorated_pot_side".to_string();
            if item.ends_with("_pottery_sherd") {
                let pattern = format!("entity/decorated_pot/{}", item.replace("_pottery_sherd", "_pottery_pattern"));
                if is_id_path(&item) && self.textures.exists(&pattern) {
                    texture = pattern;
                }
            }
            let t = self.tex(&texture, 16, 16, Mode::Solid);
            let side = side.bx_full(1, 0, 0.0, 0.0, 0.0, 14.0, 16.0, 0.0, 0.0, false, Some(&[Direction::North]));
            self.draw(out, &side, &pose, &t);
        }
    }

    fn conduit(&self, out: &mut Vec<Quad>) {
        let t = self.tex("entity/conduit/base", 32, 16, Mode::Solid);
        self.draw(out, &Part::new().bx(0, 0, -3.0, -3.0, -3.0, 6.0, 6.0, 6.0), &Pose::new().translate(0.5, 0.5, 0.5), &t);
    }

    fn enchanting_table_book(&self, out: &mut Vec<Quad>) {
        // floating above the table, closed, as when no player is near
        let pose = Pose::new().translate(0.5, 0.75, 0.5).translate(0.0, 0.1, 0.0).rot_z(80f64.to_radians());
        self.book(out, &pose, 0.1, 0.9, 0.0);
    }

    fn lectern_book(&self, out: &mut Vec<Quad>, s: &BlockState) {
        let f = facing(s, Direction::North);
        let pose = Pose::new()
            .translate(0.5, 1.0625, 0.5)
            .rot_y(-y_rot(f.clockwise()))
            .rot_z(67.5f64.to_radians())
            .translate(0.0, -0.125, 0.0);
        self.book(out, &pose, 0.1, 0.9, 1.2);
    }

    fn book(&self, out: &mut Vec<Quad>, pose: &Pose, right_flip: f32, left_flip: f32, open: f32) {
        let f = 1.25f32 * open;
        let x = (f as f64).sin() as f32;
        let book = Part::new()
            .add(Part::new().at(0.0, 0.0, -1.0).rot(0.0, PI + f, 0.0).bx(0, 0, -6.0, -5.0, -0.005, 6.0, 10.0, 0.005)) // left cover
            .add(Part::new().at(0.0, 0.0, 1.0).rot(0.0, -f, 0.0).bx(16, 0, 0.0, -5.0, -0.005, 6.0, 10.0, 0.005)) // right cover
            .add(Part::new().rot(0.0, PI / 2.0, 0.0).bx(12, 0, -1.0, -5.0, 0.0, 2.0, 10.0, 0.005)) // spine
            .add(Part::new().at(x, 0.0, 0.0).rot(0.0, f, 0.0).bx(0, 10, 0.0, -4.0, -0.99, 5.0, 8.0, 1.0)) // left pages
            .add(Part::new().at(x, 0.0, 0.0).rot(0.0, -f, 0.0).bx(12, 10, 0.0, -4.0, -0.01, 5.0, 8.0, 1.0)) // right pages
            .add(Part::new().at(x, 0.0, 0.0).rot(0.0, f - f * 2.0 * right_flip, 0.0).bx(24, 10, 0.0, -4.0, 0.0, 5.0, 8.0, 0.005))
            .add(Part::new().at(x, 0.0, 0.0).rot(0.0, f - f * 2.0 * left_flip, 0.0).bx(24, 10, 0.0, -4.0, 0.0, 5.0, 8.0, 0.005));
        let t = self.tex("entity/enchantment/enchanting_table_book", 64, 32, Mode::Solid);
        self.draw(out, &book, pose, &t);
    }

    // ------------------------------------------------------------------ end portals

    fn end_portal(&self, out: &mut Vec<Quad>, gateway: bool) {
        let layer = self.end_portal_layer();
        let grid = self.textures.grid(layer);
        for d in Direction::ALL {
            let (mut from, mut to) = ([0.0f32; 3], [16.0f32; 3]);
            if !gateway {
                // the portal is a thin sheet between y=6/16 and y=12/16, seen only from above and below
                match d {
                    Direction::Up => (from[1], to[1]) = (12.0, 12.0),
                    Direction::Down => (from[1], to[1]) = (6.0, 6.0),
                    _ => continue,
                }
            }
            let mut q = Quad::new(layer, grid, Kind::Opaque);
            let c = corners(d, &from, &to);
            let uv = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
            for i in 0..4 {
                q.pos[i * 3] = c[i][0] / 16.0;
                q.pos[i * 3 + 1] = c[i][1] / 16.0;
                q.pos[i * 3 + 2] = c[i][2] / 16.0;
                q.uv[i * 2] = uv[i][0];
                q.uv[i * 2 + 1] = uv[i][1];
            }
            q.solid = true;
            q.facing = d;
            q.shade = 1.0; // the portal glows, so no side is darker
            out.push(q);
        }
    }

    /// The game draws end portals with a moving star field shader. This makes a still picture of it from the
    /// same two textures: the dark end sky with layers of tinted stars on top, repeating seamlessly per block.
    fn end_portal_layer(&self) -> u16 {
        let mut cached = self.end_portal_layer.lock().unwrap();
        if let Some(l) = *cached {
            return l;
        }
        let layer = self.textures.layer_with("generated:end_portal", || self.end_portal_image());
        *cached = Some(layer);
        layer
    }

    fn end_portal_image(&self) -> Image {
        const COLORS: [[f32; 3]; 16] = [
            [0.022087, 0.098399, 0.110818], [0.011892, 0.095924, 0.089485], [0.027636, 0.101689, 0.100326],
            [0.046564, 0.109883, 0.114838], [0.064901, 0.117696, 0.097189], [0.063761, 0.086895, 0.123646],
            [0.084817, 0.111994, 0.166380], [0.097489, 0.154120, 0.091064], [0.106152, 0.131144, 0.195191],
            [0.097721, 0.110188, 0.187229], [0.133516, 0.138278, 0.148582], [0.070006, 0.243332, 0.235792],
            [0.196766, 0.142899, 0.214696], [0.047281, 0.315338, 0.321970], [0.204675, 0.390010, 0.302066],
            [0.080955, 0.314821, 0.661491],
        ];
        let n = 64;
        let mut img = Image::new(n, n);
        let sky = self.assets.texture("minecraft:environment/end_sky").ok().flatten();
        let stars = self.assets.texture("minecraft:entity/end_portal/end_portal").ok().flatten();
        let (Some(sky), Some(stars)) = (sky, stars) else {
            img.argb.fill(0xFF0B1A1E);
            return img;
        };
        let (sw, sh) = (stars.width as i64, stars.height as i64);
        for y in 0..n {
            for x in 0..n {
                let c = sky.get(x * sky.width / n, y * sky.height / n);
                let mut r = ((c >> 16) & 255) as f32 / 255.0 * COLORS[0][0];
                let mut g = ((c >> 8) & 255) as f32 / 255.0 * COLORS[0][1];
                let mut b = (c & 255) as f32 / 255.0 * COLORS[0][2];
                for (k, color) in COLORS.iter().enumerate().skip(1) {
                    // each layer is the star field at its own scale and offset, so stars stay sparse
                    let (repeat, ox, oy) = (1 + k as i64 % 3, k as i64 * 37, k as i64 * 91);
                    let sx = (x as i64 * sw * repeat / n as i64 + ox).rem_euclid(sw);
                    let sy = (y as i64 * sh * repeat / n as i64 + oy).rem_euclid(sh);
                    let v = (stars.argb[(sy * sw + sx) as usize] & 255) as f32 / 255.0;
                    r += v * color[0];
                    g += v * color[1];
                    b += v * color[2];
                }
                img.set(x, y, 0xFF000000 | channel(r) << 16 | channel(g) << 8 | channel(b));
            }
        }
        img
    }

    // ------------------------------------------------------------------ copper golem statues

    /*
     * Copper golem statue shapes and poses are ported from deepslate by Misode
     * (https://github.com/misode/deepslate, MIT License, Copyright (c) 2021 Misode; see THIRD_PARTY_NOTICES.txt).
     * Shapes are block-model style boxes: from/to in pixels and per-face UVs in sixteenths of the texture.
     */

    fn copper_golem_statue(&self, out: &mut Vec<Quad>, s: &BlockState) {
        let p = s.path().replace("waxed_", "");
        let age = p.replace("copper_golem_statue", "").replace('_', "");
        let t = self.tex(
            &format!("entity/copper_golem/copper_golem{}", if age.is_empty() { String::new() } else { format!("_{age}") }),
            64,
            64,
            Mode::Cutout,
        );

        let turn: f64 = match facing(s, Direction::South) {
            Direction::West => (PI / 2.0) as f64,
            Direction::South => PI as f64,
            Direction::East => (PI * 3.0 / 2.0) as f64,
            _ => 0.0,
        };
        let base = Pose::new().translate(0.5, 0.5, 0.5).rot_y(turn).translate(-0.5, -0.5, -0.5);

        const HEAD: &[[f32; 36]] = &[
            [4.0, 11.0, 3.0, 12.0, 16.0, 13.0, 0.0, 2.5, 2.5, 3.75, 0.0, 2.5, 2.5, 4.5, 3.75, 0.0, 4.5, 2.5, 6.5, 3.75, 0.0, 7.0, 2.5, 9.0, 3.75, 0.0, 2.5, 0.0, 4.5, 2.5, 180.0, 4.5, 0.0, 6.5, 2.5, 180.0],
            [7.0, 10.0, 2.0, 9.0, 13.0, 4.0, 14.0, 0.5, 14.5, 1.25, 0.0, 14.5, 0.5, 15.0, 1.25, 0.0, 15.0, 0.5, 15.5, 1.25, 0.0, 15.5, 0.5, 16.0, 1.25, 0.0, 14.5, 0.0, 15.0, 0.5, 180.0, 15.0, 0.0, 15.5, 0.5, 180.0],
            [7.0, 16.0, 7.0, 9.0, 20.0, 9.0, 9.25, 2.5, 9.75, 3.5, 0.0, 9.75, 2.5, 10.25, 3.5, 0.0, 10.25, 2.5, 10.75, 3.5, 0.0, 10.75, 2.5, 11.25, 3.5, 0.0, 9.75, 2.0, 10.25, 2.5, 0.0, 10.25, 2.0, 10.75, 2.5, 0.0],
            [6.0, 20.0, 6.0, 10.0, 24.0, 10.0, 9.25, 1.0, 10.25, 2.0, 0.0, 10.25, 1.0, 11.25, 2.0, 0.0, 11.25, 1.0, 12.25, 2.0, 0.0, 12.25, 1.0, 13.25, 2.0, 0.0, 10.25, 0.0, 11.25, 1.0, 180.0, 11.25, 0.0, 12.25, 1.0, 180.0],
        ];
        const BODY: &[[f32; 36]] = &[
            [4.0, 5.0, 5.0, 12.0, 11.0, 11.0, 0.0, 5.25, 1.5, 6.75, 0.0, 1.5, 5.25, 3.5, 6.75, 0.0, 3.5, 5.25, 5.0, 6.75, 0.0, 5.0, 5.25, 7.0, 6.75, 0.0, 1.5, 3.75, 3.5, 5.25, 0.0, 3.5, 3.75, 5.5, 5.25, 0.0],
        ];
        const RIGHT_ARM: &[[f32; 36]] = &[
            [12.0, 2.0, 6.0, 15.0, 12.0, 10.0, 9.0, 5.0, 10.0, 7.5, 0.0, 10.0, 5.0, 10.75, 7.5, 0.0, 10.75, 5.0, 11.75, 7.5, 0.0, 11.75, 5.0, 12.5, 7.5, 0.0, 10.0, 4.0, 10.75, 5.0, 180.0, 10.75, 4.0, 11.5, 5.0, 180.0],
        ];
        const LEFT_ARM: &[[f32; 36]] = &[
            [1.0, 2.0, 6.0, 4.0, 12.0, 10.0, 12.5, 5.0, 13.5, 7.5, 0.0, 13.5, 5.0, 14.25, 7.5, 0.0, 14.25, 5.0, 15.25, 7.5, 0.0, 15.25, 5.0, 16.0, 7.5, 0.0, 13.5, 4.0, 14.25, 5.0, 180.0, 14.25, 4.0, 15.0, 5.0, 180.0],
        ];
        const RIGHT_LEG: &[[f32; 36]] = &[
            [8.0, 0.0, 6.0, 12.0, 5.0, 10.0, 0.0, 7.75, 1.0, 9.0, 0.0, 1.0, 7.75, 2.0, 9.0, 0.0, 2.0, 7.75, 3.0, 9.0, 0.0, 3.0, 7.75, 4.0, 9.0, 0.0, 1.0, 6.75, 2.0, 7.75, 0.0, 2.0, 6.75, 3.0, 7.75, 0.0],
        ];
        const LEFT_LEG: &[[f32; 36]] = &[
            [4.0, 0.0, 6.0, 8.0, 5.0, 10.0, 4.0, 7.75, 5.0, 9.0, 0.0, 5.0, 7.75, 6.0, 9.0, 0.0, 6.0, 7.75, 7.0, 9.0, 0.0, 7.0, 7.75, 8.0, 9.0, 0.0, 5.0, 6.75, 6.0, 7.75, 0.0, 6.0, 6.75, 7.0, 7.75, 0.0],
        ];
        const SITTING_BODY: &[[f32; 36]] = &[
            [5.0, 6.0, 6.0, 11.0, 7.0, 12.0, 0.75, 6.25, 2.25, 6.5, 0.0, 2.25, 6.25, 3.75, 6.5, 0.0, 3.75, 6.25, 5.25, 6.5, 0.0, 5.25, 6.25, 6.75, 6.5, 0.0, 2.25, 4.75, 3.75, 6.25, 0.0, 3.75, 4.75, 5.25, 6.25, 0.0],
            [4.0, 1.0, 4.0, 12.0, 7.0, 7.0, 0.75, 5.25, 1.5, 6.75, 180.0, 1.5, 5.25, 3.5, 6.75, 180.0, 3.5, 5.25, 4.25, 6.75, 180.0, 4.25, 5.25, 6.25, 6.75, 180.0, 1.5, 4.5, 3.5, 5.25, 180.0, 3.5, 4.75, 5.5, 5.5, 180.0],
        ];

        match s.get("copper_golem_pose").unwrap_or("null") {
            "sitting" => {
                self.elements(out, &t, &base.clone().translate_px(0.0, -5.0, 2.0), BODY);
                self.elements(out, &t, &base, SITTING_BODY);
                self.elements(out, &t, &base.clone().translate_px(0.0, -4.0, 0.0), HEAD);
                let arms = base.clone().translate_px(0.0, 5.5, 6.5).rot_x(0.61086524).translate_px(0.0, -7.0, -8.0);
                self.elements(out, &t, &arms, RIGHT_ARM);
                self.elements(out, &t, &arms, LEFT_ARM);
                let legs = base.clone().translate_px(2.5, 2.5, 2.0).rot_x((PI / 2.0) as f64).translate_px(-2.5, -1.0, -7.5);
                self.elements(out, &t, &legs, RIGHT_LEG);
                self.elements(out, &t, &legs, LEFT_LEG);
            }
            "running" => {
                self.elements(out, &t, &base.clone().translate_px(0.0, 0.0, -2.0), HEAD);
                let body = base
                    .clone()
                    .translate_px(0.0, 0.0, -2.0)
                    .translate_px(-8.0, -8.0, -6.0)
                    .rot_x(-0.120399)
                    .rot_y(0.0064)
                    .rot_z(-0.0779)
                    .translate_px(6.4, 7.5, 9.5);
                self.elements(out, &t, &body, BODY);
                self.elements(out, &t, &base.clone().translate_px(0.0, 7.0, 8.0).rot_x(-1.003564).translate_px(0.0, -7.0, -5.0), RIGHT_ARM);
                let left_arm = base
                    .clone()
                    .translate_px(0.0, 7.0, 8.0)
                    .rot_x(0.872665)
                    .rot_y(0.0535)
                    .rot_z(-0.0449)
                    .translate_px(0.0, -7.0, -10.25);
                self.elements(out, &t, &left_arm, LEFT_ARM);
                self.elements(out, &t, &base.clone().translate_px(10.0, 2.5, 4.6).rot_x(0.872665).translate_px(-10.6, -1.5, -7.5), RIGHT_LEG);
                self.elements(out, &t, &base.clone().translate_px(6.0, 2.5, 10.0).rot_x(-0.7854).translate_px(-6.4, -1.5, -8.0), LEFT_LEG);
            }
            "star" => {
                self.elements(out, &t, &base, HEAD);
                self.elements(out, &t, &base, BODY);
                self.elements(out, &t, &base.clone().translate_px(11.0, 10.0, 8.0).rot_z(1.91986).translate_px(-13.5, -7.0, -8.0), RIGHT_ARM);
                self.elements(out, &t, &base.clone().translate_px(5.0, 10.0, 8.0).rot_z(-1.91986).translate_px(-2.5, -7.0, -8.0), LEFT_ARM);
                self.elements(out, &t, &base.clone().translate_px(10.75, 3.0, 8.0).rot_z(0.2618).translate_px(-10.0, -2.5, -8.0), RIGHT_LEG);
                self.elements(out, &t, &base.clone().translate_px(5.25, 3.0, 8.0).rot_z(-0.2618).translate_px(-6.0, -2.5, -8.0), LEFT_LEG);
            }
            _ => {
                for part in [BODY, HEAD, RIGHT_ARM, LEFT_ARM, RIGHT_LEG, LEFT_LEG] {
                    self.elements(out, &t, &base, part);
                }
            }
        }
    }

    /// Block-model style boxes. Each row: from xyz, to xyz, then for east, north, west, south, up, down:
    /// u1 v1 u2 v2 (sixteenths of the texture) and the face's texture rotation.
    fn elements(&self, out: &mut Vec<Quad>, tex: &Tex, pose: &Pose, rows: &[[f32; 36]]) {
        const ORDER: [Direction; 6] =
            [Direction::East, Direction::North, Direction::West, Direction::South, Direction::Up, Direction::Down];
        for r in rows {
            let (from, to) = ([r[0], r[1], r[2]], [r[3], r[4], r[5]]);
            for (f, &dir) in ORDER.iter().enumerate() {
                let o = 6 + f * 5;
                let uv = [r[o], r[o + 1], r[o + 2], r[o + 3]];
                let rotation = r[o + 4] as i32;
                let c = corners(dir, &from, &to);
                let corner_uv = [[uv[0], uv[1]], [uv[0], uv[3]], [uv[2], uv[3]], [uv[2], uv[1]]];
                let shift = ((rotation / 90) % 4 + 4) % 4;
                let uvs: [[f32; 2]; 4] = std::array::from_fn(|i| {
                    let u = corner_uv[(i + shift as usize) % 4];
                    [u[0] / 16.0, u[1] / 16.0]
                });
                self.emit(out, pose, tex, &c, &uvs, dir.dx() as f32, dir.dy() as f32, dir.dz() as f32);
            }
        }
    }

    // ------------------------------------------------------------------ model parts

    fn tex(&self, id: &str, width: u32, height: u32, mode: Mode) -> Tex {
        self.tex_tinted(id, width, height, mode, 0xFFFFFF)
    }

    fn tex_tinted(&self, id: &str, width: u32, height: u32, mode: Mode, tint: u32) -> Tex {
        let layer = self.textures.layer(&format!("minecraft:{id}"));
        Tex { layer, grid: self.textures.grid(layer), width: width as f32, height: height as f32, mode, tint }
    }

    fn draw(&self, out: &mut Vec<Quad>, part: &Part, parent: &Pose, tex: &Tex) {
        let mut p = parent.clone().translate((part.x / 16.0) as f64, (part.y / 16.0) as f64, (part.z / 16.0) as f64);
        if part.z_rot != 0.0 {
            p = p.rot_z(part.z_rot as f64);
        }
        if part.y_rot != 0.0 {
            p = p.rot_y(part.y_rot as f64);
        }
        if part.x_rot != 0.0 {
            p = p.rot_x(part.x_rot as f64);
        }
        if part.scale != 1.0 {
            p = p.scale(part.scale as f64, part.scale as f64, part.scale as f64);
        }
        for c in &part.cubes {
            self.cube(out, c, &p, tex);
        }
        for child in &part.children {
            self.draw(out, child, &p, tex);
        }
    }

    /// A box's six faces with the game's texture layout: sides in a row below the top and bottom.
    fn cube(&self, out: &mut Vec<Quad>, c: &Cube, pose: &Pose, tex: &Tex) {
        let (mut x0, y0, z0) = (c.x - c.grow, c.y - c.grow, c.z - c.grow);
        let (mut x1, y1, z1) = (c.x + c.w + c.grow, c.y + c.h + c.grow, c.z + c.d + c.grow);
        if c.mirror {
            std::mem::swap(&mut x0, &mut x1);
        }
        let v = [
            [x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0],
            [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1],
        ];
        let (w, h, d) = (c.w, c.h, c.d);
        let u0 = c.u as f32;
        let (u1, u2, u3) = (u0 + d, u0 + d + w, u0 + d + w + w);
        let (u4, u5) = (u0 + d + w + d, u0 + d + w + d + w);
        let v0 = c.v as f32;
        let (v1, v2) = (v0 + d, v0 + d + h);
        self.polygon(out, c, pose, tex, Direction::Down, [v[5], v[4], v[0], v[1]], u1, v0, u2, v1);
        self.polygon(out, c, pose, tex, Direction::Up, [v[2], v[3], v[7], v[6]], u2, v1, u3, v0);
        self.polygon(out, c, pose, tex, Direction::West, [v[0], v[4], v[7], v[3]], u0, v1, u1, v2);
        self.polygon(out, c, pose, tex, Direction::North, [v[1], v[0], v[3], v[2]], u1, v1, u2, v2);
        self.polygon(out, c, pose, tex, Direction::East, [v[5], v[1], v[2], v[6]], u2, v1, u4, v2);
        self.polygon(out, c, pose, tex, Direction::South, [v[4], v[5], v[6], v[7]], u4, v1, u5, v2);
    }

    #[allow(clippy::too_many_arguments)]
    fn polygon(&self, out: &mut Vec<Quad>, c: &Cube, pose: &Pose, tex: &Tex, dir: Direction, pos: [[f32; 3]; 4], u1: f32, v1: f32, u2: f32, v2: f32) {
        if let Some(faces) = c.faces
            && !faces.contains(&dir)
        {
            return;
        }
        let (tw, th) = (tex.width, tex.height);
        let mut pos = pos;
        let mut uv = [[u2 / tw, v1 / th], [u1 / tw, v1 / th], [u1 / tw, v2 / th], [u2 / tw, v2 / th]];
        if c.mirror {
            pos = [pos[3], pos[2], pos[1], pos[0]];
            uv = [uv[3], uv[2], uv[1], uv[0]];
        }
        let nx = if c.mirror { -dir.dx() } else { dir.dx() };
        self.emit(out, pose, tex, &pos, &uv, nx as f32, dir.dy() as f32, dir.dz() as f32);
    }

    /// One face: corners in pixels (moved by the pose), texture coordinates in 0..1, and its outward direction.
    #[allow(clippy::too_many_arguments)]
    fn emit(&self, out: &mut Vec<Quad>, pose: &Pose, tex: &Tex, pos: &[[f32; 3]; 4], uv: &[[f32; 2]; 4], nx: f32, ny: f32, nz: f32) {
        let mut q = Quad::new(tex.layer, tex.grid, tex.mode.kind());
        for i in 0..4 {
            let p = pose.point((pos[i][0] / 16.0) as f64, (pos[i][1] / 16.0) as f64, (pos[i][2] / 16.0) as f64);
            q.pos[i * 3] = p[0] as f32;
            q.pos[i * 3 + 1] = p[1] as f32;
            q.pos[i * 3 + 2] = p[2] as f32;
            q.uv[i * 2] = uv[i][0];
            q.uv[i * 2 + 1] = uv[i][1];
        }
        // skip faces with no area (the sides of flat boxes)
        let (ax, ay, az) = (q.pos[6] - q.pos[0], q.pos[7] - q.pos[1], q.pos[8] - q.pos[2]);
        let (bx, by, bz) = (q.pos[9] - q.pos[3], q.pos[10] - q.pos[4], q.pos[11] - q.pos[5]);
        let (cx, cy, cz) = (ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx);
        if cx * cx + cy * cy + cz * cz < 1e-12 {
            return;
        }

        let n = pose.direction(nx as f64, ny as f64, nz as f64);
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let (fx, fy, fz) = ((n[0] / len) as f32, (n[1] / len) as f32, (n[2] / len) as f32);
        q.facing = Direction::from_vector(fx as f64, fy as f64, fz as f64);
        q.shade = fx * fx * 0.6 + fz * fz * 0.8 + fy * fy * if fy > 0.0 { 1.0 } else { 0.5 };
        q.solid = tex.mode == Mode::Solid;
        q.tint = tex.tint;
        out.push(q);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Solid,
    Cutout,
    Translucent,
}

impl Mode {
    fn kind(self) -> Kind {
        match self {
            Mode::Solid => Kind::Opaque,
            Mode::Cutout => Kind::Cutout,
            Mode::Translucent => Kind::Translucent,
        }
    }
}

/// A texture sheet, the size the model's texture offsets are measured in, and how it is drawn.
struct Tex {
    layer: u16,
    grid: u8,
    width: f32,
    height: f32,
    mode: Mode,
    tint: u32,
}

struct Cube {
    u: i32,
    v: i32,
    x: f32,
    y: f32,
    z: f32,
    w: f32,
    h: f32,
    d: f32,
    grow: f32,
    mirror: bool,
    faces: Option<&'static [Direction]>,
}

/// Like the game's ModelPart: boxes plus child parts, placed with an offset (pixels) and rotation (radians).
struct Part {
    x: f32,
    y: f32,
    z: f32,
    x_rot: f32,
    y_rot: f32,
    z_rot: f32,
    scale: f32,
    cubes: Vec<Cube>,
    children: Vec<Part>,
}

impl Part {
    fn new() -> Part {
        Part { x: 0.0, y: 0.0, z: 0.0, x_rot: 0.0, y_rot: 0.0, z_rot: 0.0, scale: 1.0, cubes: Vec::new(), children: Vec::new() }
    }

    fn at(mut self, x: f32, y: f32, z: f32) -> Part {
        (self.x, self.y, self.z) = (x, y, z);
        self
    }

    fn rot(mut self, x_rot: f32, y_rot: f32, z_rot: f32) -> Part {
        (self.x_rot, self.y_rot, self.z_rot) = (x_rot, y_rot, z_rot);
        self
    }

    fn scale(mut self, scale: f32) -> Part {
        self.scale = scale;
        self
    }

    #[allow(clippy::too_many_arguments)]
    fn bx(self, u: i32, v: i32, x: f32, y: f32, z: f32, w: f32, h: f32, d: f32) -> Part {
        self.bx_full(u, v, x, y, z, w, h, d, 0.0, false, None)
    }

    #[allow(clippy::too_many_arguments)]
    fn bx_full(mut self, u: i32, v: i32, x: f32, y: f32, z: f32, w: f32, h: f32, d: f32, grow: f32, mirror: bool, faces: Option<&'static [Direction]>) -> Part {
        self.cubes.push(Cube { u, v, x, y, z, w, h, d, grow, mirror, faces });
        self
    }

    fn add(mut self, child: Part) -> Part {
        self.children.push(child);
        self
    }
}

fn flag(grow: f32) -> Part {
    // the flag hangs from the bar, tilted slightly as it is half-way through its sway in game
    Part::new().at(0.0, -32.0, 0.0).rot(-0.0125 * PI, 0.0, 0.0).bx_full(0, 0, -10.0, 0.0, -2.0, 20.0, 40.0, 1.0, grow, false, None)
}

/// A 4x4 transform (row-major, f64), built up like the game's PoseStack: each step applies before the previous ones.
#[derive(Clone)]
struct Pose {
    m: [f64; 16],
}

impl Pose {
    fn new() -> Pose {
        Pose { m: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0] }
    }

    fn translate(mut self, x: f64, y: f64, z: f64) -> Pose {
        for r in 0..3 {
            self.m[r * 4 + 3] += self.m[r * 4] * x + self.m[r * 4 + 1] * y + self.m[r * 4 + 2] * z;
        }
        self
    }

    /// Translation in pixels (sixteenths of a block).
    fn translate_px(self, x: f64, y: f64, z: f64) -> Pose {
        self.translate(x / 16.0, y / 16.0, z / 16.0)
    }

    fn scale(mut self, x: f64, y: f64, z: f64) -> Pose {
        for r in 0..3 {
            self.m[r * 4] *= x;
            self.m[r * 4 + 1] *= y;
            self.m[r * 4 + 2] *= z;
        }
        self
    }

    fn rot_x(self, a: f64) -> Pose {
        let (c, s) = (a.cos(), a.sin());
        self.rotate([1.0, 0.0, 0.0, 0.0, c, -s, 0.0, s, c])
    }

    fn rot_y(self, a: f64) -> Pose {
        let (c, s) = (a.cos(), a.sin());
        self.rotate([c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c])
    }

    fn rot_z(self, a: f64) -> Pose {
        let (c, s) = (a.cos(), a.sin());
        self.rotate([c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0])
    }

    fn rotate(mut self, r: [f64; 9]) -> Pose {
        for row in 0..3 {
            let (a, b, c) = (self.m[row * 4], self.m[row * 4 + 1], self.m[row * 4 + 2]);
            for col in 0..3 {
                self.m[row * 4 + col] = a * r[col] + b * r[3 + col] + c * r[6 + col];
            }
        }
        self
    }

    fn point(&self, x: f64, y: f64, z: f64) -> [f64; 3] {
        let m = &self.m;
        [
            m[0] * x + m[1] * y + m[2] * z + m[3],
            m[4] * x + m[5] * y + m[6] * z + m[7],
            m[8] * x + m[9] * y + m[10] * z + m[11],
        ]
    }

    fn direction(&self, x: f64, y: f64, z: f64) -> [f64; 3] {
        let m = &self.m;
        [m[0] * x + m[1] * y + m[2] * z, m[4] * x + m[5] * y + m[6] * z, m[8] * x + m[9] * y + m[10] * z]
    }
}

// ------------------------------------------------------------------ helpers

fn is_chest(p: &str) -> bool {
    p == "chest" || p == "trapped_chest" || p == "ender_chest" || p.ends_with("copper_chest")
}

fn skull_type(p: &str) -> Option<&'static str> {
    Some(match p {
        "skeleton_skull" | "skeleton_wall_skull" => "skeleton",
        "wither_skeleton_skull" | "wither_skeleton_wall_skull" => "wither_skeleton",
        "zombie_head" | "zombie_wall_head" => "zombie",
        "player_head" | "player_wall_head" => "player",
        "creeper_head" | "creeper_wall_head" => "creeper",
        "dragon_head" | "dragon_wall_head" => "dragon",
        "piglin_head" | "piglin_wall_head" => "piglin",
        _ => return None,
    })
}

/// The parts of the saved block entity data that change the looks.
fn data_key(path: &str, nbt: &Compound) -> String {
    if nbt.is_empty() {
        return String::new();
    }
    if path.ends_with("_banner") {
        return patterns(nbt).iter().map(|(p, c)| format!("|{p}/{c}")).collect();
    }
    if path.starts_with("player_") {
        return skins::profile_key(nbt).map(|k| format!("|{k}")).unwrap_or_default();
    }
    if path == "decorated_pot" {
        return format!("|{}", sherds(nbt).join(","));
    }
    String::new()
}

/// Banner patterns as (texture name, dye colour), at most 16 like in game.
fn patterns(nbt: &Compound) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut list = nbt.list("patterns");
    let old = list.is_empty();
    if old {
        list = nbt.list("Patterns");
    }
    for o in list {
        let Tag::Compound(m) = o else { continue };
        let (pattern, color): (Option<String>, Option<String>) = if old {
            let c = m.get_int("Color", -1);
            (
                OLD_PATTERNS.iter().find(|(k, _)| *k == m.get_string("Pattern", "")).map(|(_, v)| v.to_string()),
                (0..16).contains(&c).then(|| DYE_BY_ID[c as usize].to_string()),
            )
        } else {
            let pattern = match m.get("pattern") {
                Some(Tag::String(s)) => Some(s.clone()),
                Some(Tag::Compound(p)) => match p.get("asset_id") {
                    Some(Tag::String(s)) => Some(s.clone()),
                    _ => None,
                },
                _ => None,
            };
            let color = match m.get("color") {
                Some(Tag::String(s)) => Some(s.clone()),
                _ => None,
            };
            (pattern, color)
        };
        let (Some(pattern), Some(color)) = (pattern, color) else { continue };
        if !is_id_path(pattern.strip_prefix("minecraft:").unwrap_or(&pattern)) {
            continue;
        }
        out.push((pattern.replace("minecraft:", ""), color));
        if out.len() == 16 {
            break;
        }
    }
    out
}

/// `[a-z0-9_]+`
fn is_id_path(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn sherds(nbt: &Compound) -> Vec<String> {
    let mut out: Vec<String> = nbt
        .list("sherds")
        .iter()
        .take(4)
        .map(|o| match o {
            Tag::String(s) => s.clone(),
            _ => "minecraft:brick".into(),
        })
        .collect();
    while out.len() < 4 {
        out.push("minecraft:brick".into());
    }
    out
}

fn facing(s: &BlockState, fallback: Direction) -> Direction {
    match s.get("facing").and_then(Direction::by_name) {
        None | Some(Direction::Up) | Some(Direction::Down) => fallback,
        Some(d) => d,
    }
}

/// The game's angle for a horizontal direction, in radians: south 0, west 90, north 180, east 270 degrees.
fn y_rot(d: Direction) -> f64 {
    let deg: f64 = match d {
        Direction::West => 90.0,
        Direction::North => 180.0,
        Direction::East => 270.0,
        _ => 0.0,
    };
    deg.to_radians()
}

/// Java's `Math.round(float)`: the closest int, halves rounding up, clamped to 0..255.
fn channel(v: f32) -> u32 {
    let x = v * 255.0;
    let f = x.floor();
    let r = if x - f >= 0.5 { f + 1.0 } else { f };
    r.clamp(0.0, 255.0) as u32
}
