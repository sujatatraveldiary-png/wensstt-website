//! Turns block states into textured quads using Minecraft's own blockstate and model files, the same way
//! the game does: pick the variant (or multipart pieces), follow model parents, resolve #texture references,
//! then apply element and variant rotations. A port of `BlockModels.java`; float maths is done in the same
//! order and precision so the quads come out the same.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};

use crate::minecraft::assets::Assets;
use crate::minecraft::block_entities;
use crate::minecraft::direction::Direction;
use crate::minecraft::textures::{Kind, Textures};
use crate::minecraft::tints;
use crate::schematic::BlockState;

/// One textured face, in block units (0..1).
#[derive(Debug, Clone)]
pub struct Quad {
    /// 4 corners, xyz
    pub pos: [f32; 12],
    /// 4 corners, uv in 0..1
    pub uv: [f32; 8],
    pub layer: u16,
    /// The layer's pixel grid (see `Layer::grid`), kept here so meshing needs no texture lookups.
    pub grid: u8,
    pub kind: Kind,
    pub tint: u32,
    /// hidden when the neighbour on this side covers it
    pub cullface: Option<Direction>,
    /// Minecraft's per-face brightness
    pub shade: f32,
    /// closest axis direction of the normal
    pub facing: Direction,
    /// lies flat on the block boundary (gets ambient occlusion)
    pub axis_aligned: bool,
    /// drawn ignoring the texture's transparency (chests, banners...)
    pub solid: bool,
}

impl Quad {
    pub fn new(layer: u16, grid: u8, kind: Kind) -> Quad {
        Quad {
            pos: [0.0; 12],
            uv: [0.0; 8],
            layer,
            grid,
            kind,
            tint: 0xFFFFFF,
            cullface: None,
            shade: 1.0,
            facing: Direction::Up,
            axis_aligned: false,
            solid: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fluid {
    Water,
    Lava,
}

/// Everything needed to draw one block state.
#[derive(Debug, Default)]
pub struct Baked {
    pub quads: Vec<Quad>,
    /// solid full cube that hides its neighbours' faces
    pub occludes: bool,
    /// full cube, see-through, hides faces against the same block (glass)
    pub self_culling: bool,
    pub ambient_occlusion: bool,
    /// set when the block is or contains a fluid
    pub fluid: Option<Fluid>,
    /// 0 = source
    pub fluid_level: f32,
    pub invisible: bool,
    /// counts as solid ground for water surfaces (roughly the game's "solid" flag)
    pub solid: bool,
    /// water next to it shows the overlay texture (glass, leaves, ice...)
    pub water_overlay: bool,
}

const INVISIBLE: &[&str] = &["air", "cave_air", "void_air", "barrier", "light", "structure_void", "moving_piston"];
/// Blocks that always stand in water, without a waterlogged property.
const WATER_PLANTS: &[&str] = &["kelp", "kelp_plant", "seagrass", "tall_seagrass"];
const WATER_OVERLAY: &[&str] = &["ice", "frosted_ice", "blue_ice", "slime_block", "honey_block"];

struct Model {
    textures: HashMap<String, Value>,
    elements: Vec<Value>,
    ambient_occlusion: bool,
}

struct Variant {
    model: String,
    x: i32,
    y: i32,
    uvlock: bool,
}

pub struct BlockModels {
    assets: Arc<Assets>,
    textures: Arc<Textures>,
    cache: Mutex<HashMap<BlockState, Arc<Baked>>>,
    models: Mutex<HashMap<String, Arc<Model>>>,
    blockstates: Mutex<HashMap<String, Arc<Value>>>,
}

type R<T> = Result<T, String>;

impl BlockModels {
    pub fn new(assets: Arc<Assets>, textures: Arc<Textures>) -> BlockModels {
        BlockModels {
            assets,
            textures,
            cache: Mutex::new(HashMap::new()),
            models: Mutex::new(HashMap::new()),
            blockstates: Mutex::new(HashMap::new()),
        }
    }

    pub fn textures(&self) -> &Arc<Textures> {
        &self.textures
    }

    pub fn get(&self, state: &BlockState) -> Arc<Baked> {
        if let Some(b) = self.cache.lock().unwrap().get(state) {
            return b.clone();
        }
        let b = Arc::new(self.bake(state));
        self.cache.lock().unwrap().insert(state.clone(), b.clone());
        b
    }

    // ------------------------------------------------------------------ baking

    fn bake(&self, state: &BlockState) -> Baked {
        let mut baked = Baked { ambient_occlusion: true, ..Default::default() };
        let path = state.path();
        baked.water_overlay = path.ends_with("glass") || path.ends_with("leaves") || WATER_OVERLAY.contains(&path);
        if INVISIBLE.contains(&path) {
            baked.invisible = true;
            baked.solid = path == "barrier";
            return baked;
        }
        if path == "water" || path == "bubble_column" || path == "lava" {
            baked.fluid = Some(if path == "lava" { Fluid::Lava } else { Fluid::Water });
            baked.fluid_level = parse_int(state.get("level"), 0) as f32;
            baked.ambient_occlusion = false;
            return baked;
        }
        if state.get("waterlogged") == Some("true") || WATER_PLANTS.contains(&path) {
            baked.fluid = Some(Fluid::Water);
        }

        if let Err(e) = self.add_variants(&mut baked, state) {
            eprintln!("Could not load model for {state}: {e}");
        }

        // decide whether this block is a full cube that can hide neighbouring faces
        let mut covered = [false; 6];
        let mut all_opaque = true;
        for q in &baked.quads {
            if let Some(c) = q.cullface
                && q.axis_aligned
                && covers_face(q, c)
            {
                covered[c as usize] = true;
            }
            if q.kind != Kind::Opaque {
                all_opaque = false;
            }
        }
        let full = covered.iter().all(|&c| c);
        baked.occludes = full && all_opaque;
        baked.self_culling = full && !all_opaque && !path.ends_with("leaves");
        baked.solid = solid(path, &baked.quads);
        baked
    }

    fn add_variants(&self, baked: &mut Baked, state: &BlockState) -> R<()> {
        for v in self.variants(state)? {
            let Some(m) = self.model(&v.model)? else { continue };
            if !m.ambient_occlusion {
                baked.ambient_occlusion = false;
            }
            if m.elements.is_empty() {
                // blocks the game draws with code have no model elements: block_entities draws the ones it
                // knows (chests, heads, banners...), anything else gets a simple box
                if !block_entities::draws(state) {
                    self.add_fallback(baked, state, &m)?;
                }
            } else {
                for e in &m.elements {
                    self.add_element(baked, state, &m, e, &v)?;
                }
            }
        }
        Ok(())
    }

    fn variants(&self, state: &BlockState) -> R<Vec<Variant>> {
        let bs = {
            let cached = self.blockstates.lock().unwrap().get(&state.name).cloned();
            match cached {
                Some(bs) => bs,
                None => {
                    let bs = match self.assets.json("blockstates", &state.name) {
                        Ok(Some(v)) => Arc::new(v),
                        Ok(None) => Arc::new(Value::Object(Map::new())),
                        // a damaged file is an error for this block (not cached, like the Java version)
                        Err(e) => return Err(e),
                    };
                    self.blockstates.lock().unwrap().insert(state.name.clone(), bs.clone());
                    bs
                }
            }
        };
        let bs = obj(&bs)?;
        let mut out = Vec::new();
        if let Some(variants) = bs.get("variants") {
            for (key, value) in obj(variants)? {
                if matches_variant_key(state, key) {
                    out.push(to_variant(value)?);
                    break;
                }
            }
        } else if let Some(parts) = bs.get("multipart") {
            for part in arr(parts)? {
                let p = obj(part)?;
                let applies = match p.get("when") {
                    None => true,
                    Some(w) => matches_when(state, obj(w)?)?,
                };
                if applies {
                    out.push(to_variant(p.get("apply").ok_or("multipart part without apply")?)?);
                }
            }
        }
        if out.is_empty() && bs.is_empty() {
            // no blockstate file at all (modded or unknown block): try a model with the same name
            out.push(Variant { model: state.name.replace(':', ":block/"), x: 0, y: 0, uvlock: false });
        }
        Ok(out)
    }

    // ------------------------------------------------------------------ models

    fn model(&self, id: &str) -> R<Option<Arc<Model>>> {
        let id = if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") };
        if let Some(m) = self.models.lock().unwrap().get(&id) {
            return Ok(Some(m.clone()));
        }
        let mut m = Model { textures: HashMap::new(), elements: Vec::new(), ambient_occlusion: true };
        // walk up the parent chain; the child's textures and elements win
        let mut current = Some(id.clone());
        let mut have_elements = false;
        let mut depth = 0;
        while let Some(cur) = current.take() {
            if depth >= 32 {
                break;
            }
            let json = match self.assets.json("models", &cur) {
                Ok(Some(j)) => j,
                Ok(None) if depth > 0 => break,
                _ => return Ok(None),
            };
            let json = obj(&json)?;
            if let Some(t) = json.get("textures") {
                for (k, v) in obj(t)? {
                    m.textures.entry(k.clone()).or_insert_with(|| v.clone());
                }
            }
            if !have_elements && let Some(els) = json.get("elements") {
                m.elements = arr(els)?.iter().map(|e| obj(e).map(|_| e.clone())).collect::<R<_>>()?;
                have_elements = true;
            }
            if depth == 0 && let Some(ao) = json.get("ambientocclusion") {
                m.ambient_occlusion = as_bool(ao)?;
            }
            current = json.get("parent").map(as_string).transpose()?;
            if current.as_deref().is_some_and(|c| c.starts_with("builtin/")) {
                break;
            }
            depth += 1;
        }
        let m = Arc::new(m);
        self.models.lock().unwrap().insert(id, m.clone());
        Ok(Some(m))
    }

    // ------------------------------------------------------------------ geometry

    fn add_element(&self, baked: &mut Baked, state: &BlockState, m: &Model, e: &Value, v: &Variant) -> R<()> {
        let e = obj(e)?;
        let from = vec3(e.get("from"))?;
        let to = vec3(e.get("to"))?;
        let shade = match e.get("shade") {
            Some(s) => as_bool(s)?,
            None => true,
        };
        let shade_override = match e.get("shade_direction_override") {
            Some(s) => Direction::by_name(&as_string(s)?),
            None => None,
        };

        // element rotation (around its own origin)
        let mut rot: Option<[f32; 9]> = None;
        let mut origin = [8.0f32, 8.0, 8.0];
        let mut scale = [1.0f32, 1.0, 1.0];
        if let Some(r) = e.get("rotation") {
            let r = obj(r)?;
            if let Some(o) = r.get("origin") {
                origin = vec3(Some(o))?;
            }
            if let Some(axis) = r.get("axis") {
                let angle = as_f32(r.get("angle").ok_or("rotation without angle")?)?;
                let axis = as_string(axis)?;
                rot = Some(match axis.as_str() {
                    "x" => mat::rot_x(angle),
                    "z" => mat::rot_z(angle),
                    _ => mat::rot_y(angle),
                });
                let rescale = match r.get("rescale") {
                    Some(s) => as_bool(s)?,
                    None => false,
                };
                if rescale && angle % 90.0 != 0.0 {
                    let s = (1.0 / (angle.abs() as f64).to_radians().cos()) as f32;
                    scale = match axis.as_str() {
                        "x" => [1.0, s, s],
                        "z" => [s, s, 1.0],
                        _ => [s, 1.0, s],
                    };
                }
            } else {
                let get = |k: &str| r.get(k).map(as_f32).transpose().map(|v| v.unwrap_or(0.0));
                let (rx, ry, rz) = (get("x")?, get("y")?, get("z")?);
                rot = Some(mat::mul(&mat::rot_x(rx), &mat::mul(&mat::rot_y(ry), &mat::rot_z(rz))));
            }
        }
        let element_rotated = rot.is_some();
        // blockstate rotation (around the block centre): x first, then y
        let variant_rot = mat::mul(&mat::rot_y(-v.y as f32), &mat::rot_x(-v.x as f32));

        let faces = obj(e.get("faces").ok_or("element without faces")?)?;
        for (name, face) in faces {
            let Some(dir) = Direction::by_name(name) else { continue };
            let face = obj(face)?;
            let tex = match face.get("texture") {
                Some(t) => resolve_texture(m, &as_string(t)?)?,
                None => None,
            };
            let Some((tex_id, translucent)) = tex else { continue };

            let mut pos = [0.0f32; 12];
            let face_corners = corners(dir, &from, &to);
            for i in 0..4 {
                let mut p = face_corners[i];
                if let Some(rot) = &rot {
                    let d = mat::apply(rot, [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]]);
                    p = [d[0] * scale[0] + origin[0], d[1] * scale[1] + origin[1], d[2] * scale[2] + origin[2]];
                }
                let c = mat::apply(&variant_rot, [p[0] - 8.0, p[1] - 8.0, p[2] - 8.0]);
                pos[i * 3] = (c[0] + 8.0) / 16.0;
                pos[i * 3 + 1] = (c[1] + 8.0) / 16.0;
                pos[i * 3 + 2] = (c[2] + 8.0) / 16.0;
            }

            // texture coordinates
            let mut uv_rotation = match face.get("rotation") {
                Some(r) => as_i32(r)?,
                None => 0,
            };
            let world_dir = rotate_dir(dir, &variant_rot);
            let uv: [f32; 4] = if v.uvlock && (v.x != 0 || v.y != 0) && rot.is_none() {
                // keep the texture lined up with the world: derive UVs from where the face ended up
                let a = mat::apply(&variant_rot, [from[0] - 8.0, from[1] - 8.0, from[2] - 8.0]);
                let b = mat::apply(&variant_rot, [to[0] - 8.0, to[1] - 8.0, to[2] - 8.0]);
                let wf: [f32; 3] = std::array::from_fn(|k| a[k].min(b[k]) + 8.0);
                let wt: [f32; 3] = std::array::from_fn(|k| a[k].max(b[k]) + 8.0);
                uv_rotation = 0;
                // the face's own vertex order rotated with the block, so re-order corners to match
                let wc = corners(world_dir, &wf, &wt);
                for i in 0..4 {
                    pos[i * 3] = wc[i][0] / 16.0;
                    pos[i * 3 + 1] = wc[i][1] / 16.0;
                    pos[i * 3 + 2] = wc[i][2] / 16.0;
                }
                default_uv(world_dir, &wf, &wt)
            } else if let Some(uv) = face.get("uv") {
                vec4(uv)?
            } else {
                default_uv(dir, &from, &to)
            };
            let corner_uv = [[uv[0], uv[1]], [uv[0], uv[3]], [uv[2], uv[3]], [uv[2], uv[1]]];
            let shift = ((uv_rotation / 90) % 4 + 4) % 4;
            let layer = self.textures.layer(&tex_id);
            let kind = if translucent { Kind::Translucent } else { self.textures.kind(layer) };
            let mut q = Quad::new(layer, self.textures.grid(layer), kind);
            q.pos = pos;
            for i in 0..4 {
                let c = corner_uv[(i + shift as usize) % 4];
                q.uv[i * 2] = c[0] / 16.0;
                q.uv[i * 2 + 1] = c[1] / 16.0;
            }

            q.cullface = match face.get("cullface") {
                Some(c) => Direction::by_name(&as_string(c)?).map(|d| rotate_dir(d, &variant_rot)),
                None => None,
            };
            let tint_index = match face.get("tintindex") {
                Some(t) => as_i32(t)?,
                None => -1,
            };
            if tint_index >= 0 {
                q.tint = tints::color(state, tint_index);
            }

            let n = normal(&q.pos);
            q.facing = Direction::from_vector(n[0] as f64, n[1] as f64, n[2] as f64);
            q.shade = if !shade {
                1.0
            } else if let Some(o) = shade_override {
                rotate_dir(o, &variant_rot).shade()
            } else {
                n[0] * n[0] * 0.6 + n[2] * n[2] * 0.8 + n[1] * n[1] * if n[1] > 0.0 { 1.0 } else { 0.5 }
            };
            q.axis_aligned = !element_rotated && on_boundary(&q);
            baked.quads.push(q);
        }
        Ok(())
    }

    /// Simple box for blocks the game draws with special code that block_entities doesn't know.
    fn add_fallback(&self, baked: &mut Baked, state: &BlockState, m: &Model) -> R<()> {
        let Some((tex_id, _)) = resolve_texture(m, "#particle")? else { return Ok(()) };
        let p = state.path();
        let (mut from, mut to) = ([0.0f32, 0.0, 0.0], [16.0f32, 16.0, 16.0]);
        if p.ends_with("chest") {
            (from, to) = ([1.0, 0.0, 1.0], [15.0, 14.0, 15.0]);
        } else if p.ends_with("_bed") {
            to = [16.0, 9.0, 16.0];
        } else if p.ends_with("_skull") || p.ends_with("_head") {
            (from, to) = ([4.0, 0.0, 4.0], [12.0, 8.0, 12.0]);
        } else if p.ends_with("banner") {
            (from, to) = ([7.0, 0.0, 7.0], [9.0, 16.0, 9.0]);
        } else if p == "decorated_pot" {
            (from, to) = ([1.0, 0.0, 1.0], [15.0, 16.0, 15.0]);
        } else if p == "conduit" {
            (from, to) = ([5.0, 5.0, 5.0], [11.0, 11.0, 11.0]);
        } else if p == "end_portal" || p == "end_gateway" {
            (from, to) = ([0.0, 12.0, 0.0], [16.0, 12.01, 16.0]);
        }
        let mut faces = Map::new();
        for d in Direction::ALL {
            let mut f = Map::new();
            f.insert("texture".into(), Value::String(tex_id.clone()));
            let on_edge = match d {
                Direction::Down => from[1] == 0.0,
                Direction::Up => to[1] == 16.0,
                Direction::North => from[2] == 0.0,
                Direction::South => to[2] == 16.0,
                Direction::West => from[0] == 0.0,
                Direction::East => to[0] == 16.0,
            };
            if on_edge {
                f.insert("cullface".into(), Value::String(direction_name(d).into()));
            }
            faces.insert(direction_name(d).into(), Value::Object(f));
        }
        let num = |v: f32| Value::from(v as f64);
        let mut element = Map::new();
        element.insert("from".into(), Value::Array(from.iter().map(|&v| num(v)).collect()));
        element.insert("to".into(), Value::Array(to.iter().map(|&v| num(v)).collect()));
        element.insert("faces".into(), Value::Object(faces));
        self.add_element(baked, state, m, &Value::Object(element), &Variant { model: String::new(), x: 0, y: 0, uvlock: false })
    }
}

fn direction_name(d: Direction) -> &'static str {
    match d {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

/// Rough stand-in for the game's "solid" flag, which decides where a water surface slopes down: the shape is
/// on average at least about 3/4 of a block in size, or a full block tall. Plants, rails and other flat or
/// see-through-the-middle shapes (no face on the block's outline) don't count.
fn solid(path: &str, quads: &[Quad]) -> bool {
    if path == "ladder" {
        return true;
    }
    if quads.is_empty() {
        return path.contains("chest") || path.ends_with("shulker_box") || path == "decorated_pot";
    }
    let (mut min, mut max) = ([f32::MAX; 3], [-f32::MAX; 3]);
    let mut outline = false;
    for q in quads {
        for i in 0..12 {
            min[i % 3] = min[i % 3].min(q.pos[i]);
            max[i % 3] = max[i % 3].max(q.pos[i]);
        }
        outline |= q.axis_aligned;
    }
    let (sx, sy, sz) = (max[0] - min[0], max[1] - min[1], max[2] - min[2]);
    outline && ((sx + sy + sz) / 3.0 >= 0.729 || sy >= 0.999)
}

fn covers_face(q: &Quad, cullface: Direction) -> bool {
    let (mut min_a, mut max_a, mut min_b, mut max_b) = (1.0f32, 0.0f32, 1.0f32, 0.0f32);
    for i in 0..4 {
        let (a, b) = match cullface {
            Direction::Up | Direction::Down => (q.pos[i * 3], q.pos[i * 3 + 2]),
            Direction::North | Direction::South => (q.pos[i * 3], q.pos[i * 3 + 1]),
            _ => (q.pos[i * 3 + 1], q.pos[i * 3 + 2]),
        };
        min_a = min_a.min(a);
        max_a = max_a.max(a);
        min_b = min_b.min(b);
        max_b = max_b.max(b);
    }
    min_a < 0.001 && max_a > 0.999 && min_b < 0.001 && max_b > 0.999
}

fn on_boundary(q: &Quad) -> bool {
    let axis = match q.facing {
        Direction::Up | Direction::Down => 1,
        Direction::North | Direction::South => 2,
        _ => 0,
    };
    let v = q.pos[axis];
    for i in 1..4 {
        if ((q.pos[i * 3 + axis] - v).abs() as f64) > 1e-4 {
            return false;
        }
    }
    let positive = q.facing.dx() + q.facing.dy() + q.facing.dz() > 0;
    ((v - if positive { 1.0 } else { 0.0 }).abs() as f64) < 1e-4
}

/// Face corners in Minecraft's order: top-left, bottom-left, bottom-right, top-right (seen from outside).
pub fn corners(d: Direction, f: &[f32; 3], t: &[f32; 3]) -> [[f32; 3]; 4] {
    match d {
        Direction::North => [[t[0], t[1], f[2]], [t[0], f[1], f[2]], [f[0], f[1], f[2]], [f[0], t[1], f[2]]],
        Direction::South => [[f[0], t[1], t[2]], [f[0], f[1], t[2]], [t[0], f[1], t[2]], [t[0], t[1], t[2]]],
        Direction::West => [[f[0], t[1], f[2]], [f[0], f[1], f[2]], [f[0], f[1], t[2]], [f[0], t[1], t[2]]],
        Direction::East => [[t[0], t[1], t[2]], [t[0], f[1], t[2]], [t[0], f[1], f[2]], [t[0], t[1], f[2]]],
        Direction::Up => [[f[0], t[1], f[2]], [f[0], t[1], t[2]], [t[0], t[1], t[2]], [t[0], t[1], f[2]]],
        Direction::Down => [[f[0], f[1], t[2]], [f[0], f[1], f[2]], [t[0], f[1], f[2]], [t[0], f[1], t[2]]],
    }
}

fn default_uv(d: Direction, f: &[f32; 3], t: &[f32; 3]) -> [f32; 4] {
    match d {
        Direction::Down => [f[0], 16.0 - t[2], t[0], 16.0 - f[2]],
        Direction::Up => [f[0], f[2], t[0], t[2]],
        Direction::North => [16.0 - t[0], 16.0 - t[1], 16.0 - f[0], 16.0 - f[1]],
        Direction::South => [f[0], 16.0 - t[1], t[0], 16.0 - f[1]],
        Direction::West => [f[2], 16.0 - t[1], t[2], 16.0 - f[1]],
        Direction::East => [16.0 - t[2], 16.0 - t[1], 16.0 - f[2], 16.0 - f[1]],
    }
}

fn rotate_dir(d: Direction, m: &[f32; 9]) -> Direction {
    let v = mat::apply(m, [d.dx() as f32, d.dy() as f32, d.dz() as f32]);
    Direction::from_vector(v[0] as f64, v[1] as f64, v[2] as f64)
}

fn normal(p: &[f32; 12]) -> [f32; 3] {
    let (ax, ay, az) = (p[3] - p[0], p[4] - p[1], p[5] - p[2]); // TL -> BL
    let (bx, by, bz) = (p[6] - p[0], p[7] - p[1], p[8] - p[2]); // TL -> BR
    let (nx, ny, nz) = (ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx);
    let len = ((nx * nx + ny * ny + nz * nz) as f64).sqrt() as f32;
    if (len as f64) < 1e-9 {
        return [0.0, 1.0, 0.0];
    }
    [nx / len, ny / len, nz / len]
}

fn resolve_texture(m: &Model, reference: &str) -> R<Option<(String, bool)>> {
    let mut translucent = false;
    let mut reference = Some(reference.to_string());
    for _ in 0..16 {
        let Some(r) = reference.take() else { return Ok(None) };
        let Some(key) = r.strip_prefix('#') else { return Ok(Some((r, translucent))) };
        let Some(e) = m.textures.get(key) else { return Ok(None) };
        if let Value::Object(o) = e {
            if let Some(f) = o.get("force_translucent")
                && as_bool(f)?
            {
                translucent = true;
            }
            reference = o.get("sprite").map(as_string).transpose()?;
        } else {
            reference = Some(as_string(e)?);
        }
    }
    Ok(None)
}

fn matches_variant_key(state: &BlockState, key: &str) -> bool {
    if key.is_empty() || key == "normal" {
        return true;
    }
    for cond in key.split(',') {
        let Some((k, v)) = cond.split_once('=') else { continue };
        if state.get(k) != Some(v) {
            return false;
        }
    }
    true
}

fn matches_when(state: &BlockState, when: &Map<String, Value>) -> R<bool> {
    if let Some(or) = when.get("OR") {
        for e in arr(or)? {
            if matches_when(state, obj(e)?)? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    if let Some(and) = when.get("AND") {
        for e in arr(and)? {
            if !matches_when(state, obj(e)?)? {
                return Ok(false);
            }
        }
        return Ok(true);
    }
    for (key, value) in when {
        let actual = state.get(key);
        let expected = as_string(value)?;
        let (negate, expected) = match expected.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, expected.as_str()),
        };
        let any = java_split(expected, '|').iter().any(|o| Some(*o) == actual);
        if any == negate {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Java's `String.split` with a single-character pattern: trailing empty parts are dropped.
fn java_split(s: &str, c: char) -> Vec<&str> {
    if !s.contains(c) {
        return vec![s];
    }
    let mut parts: Vec<&str> = s.split(c).collect();
    while parts.last() == Some(&"") {
        parts.pop();
    }
    parts
}

fn to_variant(el: &Value) -> R<Variant> {
    // a list means "pick one at random" in game; always taking the first keeps renders stable
    let o = match el {
        Value::Array(a) => obj(a.first().ok_or("empty variant list")?)?,
        other => obj(other)?,
    };
    let int = |k: &str| o.get(k).map(as_i32).transpose().map(|v| v.unwrap_or(0));
    Ok(Variant {
        model: as_string(o.get("model").ok_or("variant without model")?)?,
        x: int("x")?,
        y: int("y")?,
        uvlock: match o.get("uvlock") {
            Some(u) => as_bool(u)?,
            None => false,
        },
    })
}

// ---- Gson-like accessors: the same values are accepted as the Java version's getAsX calls ----

fn obj(v: &Value) -> R<&Map<String, Value>> {
    v.as_object().ok_or_else(|| format!("not a JSON object: {v}"))
}

fn arr(v: &Value) -> R<&Vec<Value>> {
    v.as_array().ok_or_else(|| format!("not a JSON array: {v}"))
}

fn as_string(v: &Value) -> R<String> {
    match v {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Array(a) if a.len() == 1 => as_string(&a[0]),
        other => Err(format!("not a string: {other}")),
    }
}

fn as_f32(v: &Value) -> R<f32> {
    match v {
        Value::Number(n) => n.as_f64().map(|f| f as f32).ok_or_else(|| format!("bad number {n}")),
        Value::String(s) => s.trim().parse().map_err(|_| format!("not a number: {s}")),
        Value::Array(a) if a.len() == 1 => as_f32(&a[0]),
        other => Err(format!("not a number: {other}")),
    }
}

fn as_i32(v: &Value) -> R<i32> {
    match v {
        Value::Number(n) => match n.as_i64() {
            Some(i) => Ok(i as i32),
            None => n.as_f64().map(|f| f as i32).ok_or_else(|| format!("bad number {n}")),
        },
        Value::String(s) => s.trim().parse().map_err(|_| format!("not a number: {s}")),
        Value::Array(a) if a.len() == 1 => as_i32(&a[0]),
        other => Err(format!("not a number: {other}")),
    }
}

fn as_bool(v: &Value) -> R<bool> {
    match v {
        Value::Bool(b) => Ok(*b),
        Value::Array(a) if a.len() == 1 => as_bool(&a[0]),
        Value::Object(_) | Value::Array(_) | Value::Null => Err(format!("not a boolean: {v}")),
        other => Ok(as_string(other)?.eq_ignore_ascii_case("true")),
    }
}

fn vec3(v: Option<&Value>) -> R<[f32; 3]> {
    let a = arr(v.ok_or("missing from/to")?)?;
    let get = |i: usize| a.get(i).ok_or("short vector".to_string()).and_then(as_f32);
    Ok([get(0)?, get(1)?, get(2)?])
}

fn vec4(v: &Value) -> R<[f32; 4]> {
    let a = arr(v)?;
    let get = |i: usize| a.get(i).ok_or("short uv".to_string()).and_then(as_f32);
    Ok([get(0)?, get(1)?, get(2)?, get(3)?])
}

pub fn parse_int(s: Option<&str>, def: i32) -> i32 {
    crate::minecraft::materials::parse_int(s, def)
}

/// 3x3 rotation matrices, row-major, in f32 like the Java version.
pub mod mat {
    pub fn rot_x(deg: f32) -> [f32; 9] {
        let r = (deg as f64).to_radians();
        let (c, s) = (r.cos() as f32, r.sin() as f32);
        [1.0, 0.0, 0.0, 0.0, c, -s, 0.0, s, c]
    }

    pub fn rot_y(deg: f32) -> [f32; 9] {
        let r = (deg as f64).to_radians();
        let (c, s) = (r.cos() as f32, r.sin() as f32);
        [c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c]
    }

    pub fn rot_z(deg: f32) -> [f32; 9] {
        let r = (deg as f64).to_radians();
        let (c, s) = (r.cos() as f32, r.sin() as f32);
        [c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0]
    }

    pub fn mul(a: &[f32; 9], b: &[f32; 9]) -> [f32; 9] {
        let mut o = [0.0f32; 9];
        for r in 0..3 {
            for c in 0..3 {
                o[r * 3 + c] = a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
            }
        }
        o
    }

    pub fn apply(m: &[f32; 9], v: [f32; 3]) -> [f32; 3] {
        [
            m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
            m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
            m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
        ]
    }
}
