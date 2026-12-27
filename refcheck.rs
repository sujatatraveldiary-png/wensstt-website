//! Checks against the Java bot's reference data in `reference/` (written by `bench/Reference.java`).
//! Run: `render-bot refcheck <materials|mesh> [reference dir] [project root]`.

use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::mesh::{Mesh, Mesher, Quad, encode_color};
use crate::minecraft::assets::Assets;
use crate::minecraft::block_entities::{self, BlockEntities};
use crate::minecraft::materials::Materials;
use crate::minecraft::models::{BlockModels, Quad as ModelQuad};
use crate::minecraft::skins::Skins;
use crate::minecraft::textures::{Kind, Textures};
use crate::ms;
use crate::picture::{decode_png, encode_png};
use crate::raster::{self, Options as RasterOptions, Picture};
use crate::schematic::nbt::{Compound, Tag};
use crate::schematic::{BlockState, Schematic};

#[derive(Deserialize)]
struct IndexEntry {
    dir: String,
    file: String,
    source: String,
    sha256: String,
    rendered: bool,
    error: Option<String>,
}

/// Rasterizer settings from the command line, for trying alternatives against the reference.
pub fn raster_options(args: &[String]) -> RasterOptions {
    let mut o = RasterOptions::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--samples" => {
                o.samples = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(8);
                i += 1;
            }
            "--no-cull" => o.cull_back_faces = false,
            "--no-prepass" => o.depth_prepass = false,
            _ => {}
        }
        i += 1;
    }
    o
}

/// Phase 3 check: every reference render (4 rotations of each cached schematic) drawn by the CPU
/// rasterizer and compared with the Java PNG pixel by pixel. Differences are measured on premultiplied
/// colour (what shows over a black background) and alpha, per channel in 1/255 steps. Limits: mean under
/// 2, and 99.5% of pixels with every channel within 8. Diff pictures go in `reference/diff/`.
fn render(reference: &Path, root: &Path, opts: &RasterOptions) -> i32 {
    let index: Vec<IndexEntry> = match read_json(&reference.join("index.json")) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let assets = match Assets::load("26.3", &root.join("cache")) {
        Ok(a) => Arc::new(a),
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let textures = Arc::new(Textures::new(assets.clone()));
    let models = Arc::new(BlockModels::new(assets.clone(), textures.clone()));
    let block_entities = Arc::new(BlockEntities::new(assets.clone(), textures.clone(), Skins::new(root.join("cache").join("skins"))));
    let mesher = Mesher::new(models, block_entities);
    let diff_dir = reference.join("diff");

    let (mut ok, mut over) = (0, 0);
    let mut draw_total = 0u128;
    let only = std::env::var("RB_ONLY").unwrap_or_default();
    for entry in index.iter().filter(|e| e.rendered && e.error.is_none() && (only.is_empty() || only.starts_with(&e.dir))) {
        let s = match std::fs::read(&entry.source).map_err(|e| e.to_string()).and_then(|b| Schematic::read(&b[..], u64::MAX).map_err(|e| e.to_string())) {
            Ok(s) => s,
            Err(e) => {
                println!("[check] FAIL {}: {e}", entry.dir);
                over += 1;
                continue;
            }
        };
        let mesh = mesher.build(&s);
        let layers = textures.snapshot();
        for rot in [0, 90, 180, 270] {
            if only.contains('@') && !only.ends_with(&format!("@{rot}")) {
                continue;
            }
            let java = match std::fs::read(reference.join(&entry.dir).join(format!("rot_{rot}.png"))).map_err(|e| e.to_string()).and_then(|b| decode_png(&b)) {
                Ok(p) => p,
                Err(e) => {
                    println!("[check] FAIL {} @{rot}: {e}", entry.dir);
                    over += 1;
                    continue;
                }
            };
            let t = Instant::now();
            let (pic, timing) = raster::render(&mesh, &layers, rot, 2048, opts).expect("not cancelled");
            let total = ms(t);
            draw_total += total;
            let label = format!(
                "{} @{rot} {}x{} ({} quads drawn, {total} ms: setup {}, sort {}, draw {})",
                entry.dir, pic.width, pic.height, timing.quads_drawn, timing.setup_ms, timing.sort_ms, timing.draw_ms
            );
            if (pic.width, pic.height) != (java.width, java.height) {
                println!("[check] FAIL render {label}: Java picture is {}x{}", java.width, java.height);
                over += 1;
                continue;
            }
            let d = compare_pictures(&java, &pic);
            let pass = d.mean < 2.0 && d.within_8 >= 0.995;
            println!(
                "[check] render {label}: mean {:.3}, within 8: {:.3}%, max {}{}",
                d.mean,
                d.within_8 * 100.0,
                d.max,
                if pass { "" } else { " OVER LIMIT" }
            );
            if pass {
                ok += 1;
            } else {
                over += 1;
            }
            if !pass || std::env::var_os("REFCHECK_SAVE").is_some() {
                let _ = std::fs::create_dir_all(&diff_dir);
                let name = format!("{}_{rot}", entry.dir);
                let fast = png::Compression::Fast;
                let _ = encode_png(&d.picture, fast).map(|b| std::fs::write(diff_dir.join(format!("{name}_diff.png")), b));
                let _ = encode_png(&pic, fast).map(|b| std::fs::write(diff_dir.join(format!("{name}_rust.png")), b));
            }
        }
    }
    println!("[check] render: {ok} within limits, {over} over; total render time {draw_total} ms");
    if over == 0 { 0 } else { 1 }
}

/// Compares two PNGs the way the render check does and writes the difference picture.
pub fn diff_files(a: &str, b: &str, out: &str) -> i32 {
    let load = |p: &str| std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| decode_png(&b));
    match (load(a), load(b)) {
        (Ok(a), Ok(b)) if (a.width, a.height) == (b.width, b.height) => {
            let d = compare_pictures(&a, &b);
            println!("mean {:.3}, within 8: {:.3}%, max {}", d.mean, d.within_8 * 100.0, d.max);
            let _ = encode_png(&d.picture, png::Compression::Fast).map(|bytes| std::fs::write(out, bytes));
            0
        }
        (Ok(_), Ok(_)) => {
            eprintln!("pictures differ in size");
            1
        }
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("{e}");
            1
        }
    }
}

struct PictureDiff {
    /// mean absolute difference per channel, in 1/255 steps
    mean: f64,
    /// share of pixels whose channels all differ by 8 or less
    within_8: f64,
    max: u32,
    /// difference picture: grey for small differences (times 8), red over 8
    picture: Picture,
}

fn compare_pictures(java: &Picture, rust: &Picture) -> PictureDiff {
    let n = (java.width * java.height) as usize;
    let (mut sum, mut within, mut max) = (0u64, 0usize, 0u32);
    let mut out = vec![0u8; n * 4];
    let debug = std::env::var_os("RB_STATS").is_some();
    let mut signed = [0i64; 4];
    let mut buckets = [0usize; 4];
    for i in 0..n {
        let premul = |p: &[u8]| {
            let a = p[3] as u32;
            [p[0] as u32 * a / 255, p[1] as u32 * a / 255, p[2] as u32 * a / 255, a]
        };
        let (j, r) = (premul(&java.rgba[i * 4..i * 4 + 4]), premul(&rust.rgba[i * 4..i * 4 + 4]));
        let mut worst = 0;
        for c in 0..4 {
            let d = j[c].abs_diff(r[c]);
            sum += d as u64;
            worst = worst.max(d);
            signed[c] += r[c] as i64 - j[c] as i64;
        }
        max = max.max(worst);
        buckets[match worst {
            0..=8 => 0,
            9..=16 => 1,
            17..=32 => 2,
            _ => 3,
        }] += 1;
        if worst <= 8 {
            within += 1;
            let g = (worst * 8).min(255) as u8;
            out[i * 4..i * 4 + 4].copy_from_slice(&[g, g, g, 255]);
        } else {
            out[i * 4..i * 4 + 4].copy_from_slice(&[255, (255 - worst.min(255)) as u8 / 2, 0, 255]);
        }
    }
    if debug {
        let s = signed.map(|v| v as f64 / n as f64);
        println!(
            "    signed mean rust-java r {:.3} g {:.3} b {:.3} a {:.3}; pixels by worst channel: <=8 {}, 9-16 {}, 17-32 {}, >32 {}",
            s[0], s[1], s[2], s[3], buckets[0], buckets[1], buckets[2], buckets[3]
        );
    }
    PictureDiff {
        mean: sum as f64 / (n * 4) as f64,
        within_8: within as f64 / n as f64,
        max,
        picture: Picture { width: java.width, height: java.height, rgba: out },
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SchematicInfo {
    name: String,
    author: String,
    size: [u32; 3],
    volume: u64,
    block_count: u64,
    palette: Vec<String>,
    palette_counts: Vec<u64>,
    grid_sha256: String,
    block_entity_indices: Vec<u32>,
}

#[derive(Deserialize)]
struct MaterialEntry {
    id: String,
    name: String,
    count: i64,
}

pub fn run(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some(which @ ("materials" | "mesh" | "entities" | "render")) => {
            let reference = PathBuf::from(args.get(1).map_or("reference", String::as_str));
            let root = PathBuf::from(args.get(2).map_or("..", String::as_str));
            match which {
                "materials" => materials(&reference, &root),
                "mesh" => mesh(&reference, &root),
                "entities" => entities(&reference, &root),
                _ => render(&reference, &root, &raster_options(args.get(3..).unwrap_or(&[]))),
            }
        }
        _ => {
            eprintln!(
                "usage: render-bot refcheck <materials|mesh|entities|render> [reference dir] [project root] \
                 [--samples 4|8] [--no-cull] [--no-prepass]"
            );
            2
        }
    }
}

/// Phase 1 check: every schematic parses to the same grid, palette and block entities, and gives the
/// same material list as the Java version.
fn materials(reference: &Path, root: &Path) -> i32 {
    let index: Vec<IndexEntry> = match read_json(&reference.join("index.json")) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let assets = match Assets::load("26.3", &root.join("cache")) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let materials = Materials::new(&assets);

    let (mut ok, mut failed) = (0, 0);
    let mut parse_total = 0u128;
    for entry in &index {
        let problems = check_one(entry, reference, &materials, &mut parse_total);
        if problems.is_empty() {
            ok += 1;
        } else {
            failed += 1;
            println!("[check] FAIL {} ({}):", entry.dir, entry.file);
            for p in problems {
                println!("    {p}");
            }
        }
    }
    println!("[check] materials: {ok} match, {failed} differ, parse total {parse_total} ms");
    if failed == 0 { 0 } else { 1 }
}

fn check_one(entry: &IndexEntry, reference: &Path, materials: &Materials, parse_total: &mut u128) -> Vec<String> {
    let mut problems = Vec::new();
    let bytes = match std::fs::read(&entry.source) {
        Ok(b) => b,
        Err(e) => return vec![format!("could not read {}: {e}", entry.source)],
    };
    let hash: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if hash != entry.sha256 {
        return vec!["source file changed since the reference was made".into()];
    }

    let t = Instant::now();
    let parsed = Schematic::read(&bytes[..], u64::MAX);
    let parse_ms = ms(t);
    *parse_total += parse_ms;
    let s = match (parsed, &entry.error) {
        (Err(e), Some(java)) => {
            println!("[check] {}: both reject it (Java: {java}; Rust: {e})", entry.dir);
            return problems;
        }
        (Err(e), None) => return vec![format!("Rust rejects it, Java reads it: {e}")],
        (Ok(_), Some(java)) => return vec![format!("Rust reads it, Java rejects it: {java}")],
        (Ok(s), None) => s,
    };
    println!(
        "[timing] parse {}: {parse_ms} ms ({} KB, {}x{}x{}, {} blocks)",
        entry.dir,
        bytes.len() / 1024,
        s.size_x,
        s.size_y,
        s.size_z,
        s.block_count()
    );

    let dir = reference.join(&entry.dir);
    match read_json::<SchematicInfo>(&dir.join("schematic.json")) {
        Ok(info) => {
            let palette: Vec<String> = s.palette.iter().map(|b| b.to_string()).collect();
            let mut grid = Sha256::new();
            for &b in s.blocks() {
                grid.update((b as u32).to_le_bytes());
            }
            let grid: String = grid.finalize().iter().map(|b| format!("{b:02x}")).collect();
            let mut be: Vec<u32> = s.block_entities().keys().copied().collect();
            be.sort();
            let checks = [
                ("name", info.name == s.name),
                ("author", info.author == s.author),
                ("size", info.size == [s.size_x, s.size_y, s.size_z]),
                ("volume", info.volume == s.volume()),
                ("block count", info.block_count == s.block_count()),
                ("palette", info.palette == palette),
                ("palette counts", info.palette_counts == s.palette_counts()),
                ("grid", info.grid_sha256 == grid),
                ("block entities", info.block_entity_indices == be),
            ];
            for (what, same) in checks {
                if !same {
                    problems.push(format!("{what} differs"));
                }
            }
        }
        Err(e) => problems.push(e),
    }

    match read_json::<Vec<MaterialEntry>>(&dir.join("materials.json")) {
        Ok(java) => {
            let mut rust = materials.list(&s);
            rust.sort_by(|a, b| a.id.cmp(&b.id));
            if java.len() != rust.len() {
                problems.push(format!("material count: Java {}, Rust {}", java.len(), rust.len()));
            }
            for (j, r) in java.iter().zip(&rust) {
                if j.id != r.id || j.name != r.name || j.count != r.count {
                    problems.push(format!("material: Java {} \"{}\" x{}, Rust {} \"{}\" x{}", j.id, j.name, j.count, r.id, r.name, r.count));
                }
            }
        }
        Err(e) => problems.push(e),
    }
    problems
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
    let text = std::fs::read(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))
}

#[derive(Deserialize)]
struct JavaTextures {
    ids: BTreeMap<String, u16>,
    layers: Vec<JavaLayer>,
}

#[derive(Deserialize)]
struct JavaLayer {
    kind: String,
    grid: u8,
    sha256: String,
}

#[derive(Deserialize)]
struct MeshInfo {
    opaque: BufferInfo,
    translucent: BufferInfo,
    #[serde(rename = "meshMs")]
    mesh_ms: u64,
}

#[derive(Deserialize)]
struct BufferInfo {
    quads: usize,
    ordered: String,
    unordered: String,
}

/// One quad as `Reference.java` dumps it: shader layer, then per corner x y z u v (times 4096) and r g b.
const RECORD: usize = 4 + 4 * (5 * 4 + 3);
const FNV_START: u64 = 0xcbf29ce484222325;

fn quant(f: f32) -> i32 {
    (f * 4096.0 + 0.5).floor() as i32
}

fn record(q: &Quad, java_layer: u16) -> [u8; RECORD] {
    let mut r = [0u8; RECORD];
    let shader = (java_layer as i32 * 64 + q.grid as i32) * 2 + q.solid() as i32;
    r[..4].copy_from_slice(&shader.to_le_bytes());
    let mut o = 4;
    for c in 0..4 {
        let uv = q.uv(c);
        for v in [q.pos[c][0], q.pos[c][1], q.pos[c][2], uv[0], uv[1]] {
            r[o..o + 4].copy_from_slice(&quant(v).to_le_bytes());
            o += 4;
        }
        r[o..o + 3].copy_from_slice(&q.rgb[c]);
        o += 3;
    }
    r
}

fn fnv(mut h: u64, b: &[u8]) -> u64 {
    for &x in b {
        h ^= x as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Phase 2 check: every schematic meshes to the same quads as the Java version (counts, then checksums
/// of the quantized quads; on a checksum difference, quad by quad against the Java dump, allowing one
/// unit of rounding), and every texture loads to the same pixels.
fn mesh(reference: &Path, root: &Path) -> i32 {
    let loaded: Result<(Vec<IndexEntry>, JavaTextures), String> =
        read_json(&reference.join("index.json")).and_then(|i| Ok((i, read_json(&reference.join("textures.json"))?)));
    let (index, java_tex) = match loaded {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let assets = match Assets::load("26.3", &root.join("cache")) {
        Ok(a) => Arc::new(a),
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let textures = Arc::new(Textures::new(assets.clone()));
    let models = Arc::new(BlockModels::new(assets.clone(), textures.clone()));
    let skins = Skins::new(root.join("cache").join("skins"));
    let block_entities = Arc::new(BlockEntities::new(assets.clone(), textures.clone(), skins));
    let mesher = Mesher::new(models, block_entities);

    let (mut exact, mut rounding, mut failed) = (0, 0, 0);
    let (mut rust_total, mut java_total) = (0u128, 0u64);
    for entry in index.iter().filter(|e| e.error.is_none()) {
        let dir = reference.join(&entry.dir);
        let parsed = std::fs::read(&entry.source)
            .map_err(|e| e.to_string())
            .and_then(|b| Schematic::read(&b[..], u64::MAX).map_err(|e| e.to_string()));
        let (s, info) = match parsed.and_then(|s| Ok((s, read_json::<MeshInfo>(&dir.join("mesh.json"))?))) {
            Ok(v) => v,
            Err(e) => {
                println!("[check] FAIL {}: {e}", entry.dir);
                failed += 1;
                continue;
            }
        };
        let t = Instant::now();
        let mesh = mesher.build(&s);
        let mesh_ms = ms(t);
        rust_total += mesh_ms;
        java_total += info.mesh_ms;

        // layer numbers depend on load order, so go through the texture ids to the Java numbers
        let rust_ids: HashMap<u16, String> =
            textures.ids().into_iter().filter(|(_, l)| *l != 0).map(|(id, l)| (l, id)).collect();
        let to_java = |l: u16| {
            if l == 0 { 0 } else { rust_ids.get(&l).and_then(|id| java_tex.ids.get(id)).copied().unwrap_or(u16::MAX) }
        };

        let mut same = true;
        for (quads, java) in [(&mesh.opaque, &info.opaque), (&mesh.translucent, &info.translucent)] {
            let (mut ordered, mut unordered) = (FNV_START, 0u64);
            for q in quads.iter() {
                let r = record(q, to_java(q.layer));
                ordered = fnv(ordered, &r);
                unordered = unordered.wrapping_add(fnv(FNV_START, &r));
            }
            let hex = |s: &str| u64::from_str_radix(s, 16).unwrap_or(0);
            same &= quads.len() == java.quads && ordered == hex(&java.ordered) && unordered == hex(&java.unordered);
        }
        let label = format!("{} ({} quads, Rust {mesh_ms} ms, Java {} ms)", entry.dir, mesh.quads(), info.mesh_ms);
        if same {
            exact += 1;
            println!("[check] mesh {label}: exact");
            continue;
        }
        match compare_dump(&dir, &mesh, &to_java) {
            Ok(note) => {
                rounding += 1;
                println!("[check] mesh {label}: within rounding ({note})");
            }
            Err(problems) => {
                failed += 1;
                println!("[check] FAIL mesh {label}:");
                for p in problems {
                    println!("    {p}");
                }
            }
        }
    }

    // textures: same kind, pixel grid and pixels for every id the Java run loaded
    let mut tex_failed = 0;
    for (id, &java_layer) in &java_tex.ids {
        let layer = textures.layer(id);
        if (layer == 0) != (java_layer == 0) {
            println!("[check] FAIL texture {id}: Java layer {java_layer}, Rust layer {layer}");
            tex_failed += 1;
            continue;
        }
        let Some(java) = java_tex.layers.get(java_layer as usize) else { continue };
        let rust = textures.snapshot()[layer as usize].clone();
        let kind = match rust.kind {
            Kind::Opaque => "OPAQUE",
            Kind::Cutout => "CUTOUT",
            Kind::Translucent => "TRANSLUCENT",
        };
        let sha: String = Sha256::digest(&rust.pixels).iter().map(|b| format!("{b:02x}")).collect();
        if kind != java.kind || rust.grid != java.grid || sha != java.sha256 {
            let pixels = if sha == java.sha256 { "same" } else { "differ" };
            println!("[check] FAIL texture {id}: kind {kind}/{}, grid {}/{}, pixels {pixels}", java.kind, rust.grid, java.grid);
            tex_failed += 1;
        }
    }
    println!(
        "[check] mesh: {exact} exact, {rounding} within rounding, {failed} differ; textures: {} checked, {tex_failed} differ; \
         mesh total Rust {rust_total} ms, Java {java_total} ms",
        java_tex.ids.len()
    );
    if failed == 0 && tex_failed == 0 { 0 } else { 1 }
}

/// Quad-by-quad comparison with the Java dump, allowing one unit (1/4096 block, 1/4096 of the texture,
/// 1/255 of a colour) of difference from float rounding.
fn compare_dump(dir: &Path, mesh: &Mesh, to_java: &dyn Fn(u16) -> u16) -> Result<String, Vec<String>> {
    let mut data = Vec::new();
    let read = std::fs::File::open(dir.join("quads.bin.gz"))
        .and_then(|f| flate2::read::GzDecoder::new(f).read_to_end(&mut data));
    if let Err(e) = read {
        return Err(vec![format!("could not read quads.bin.gz: {e}")]);
    }
    let count = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap()) as usize;
    let (java_opaque, java_translucent) = (count(4), count(8));
    if java_opaque != mesh.opaque.len() || java_translucent != mesh.translucent.len() {
        return Err(vec![format!(
            "quad counts: Java {java_opaque} opaque + {java_translucent} translucent, Rust {} + {}",
            mesh.opaque.len(),
            mesh.translucent.len()
        )]);
    }
    let java_records = data[12..].chunks_exact(RECORD);
    let rust_records = mesh.opaque.iter().chain(&mesh.translucent).map(|q| record(q, to_java(q.layer)));
    let mut problems = Vec::new();
    let (mut max_unit, mut max_colour, mut layer_mismatches) = (0, 0, 0);
    // how many position and uv values differ at all, to tell float noise from uv storage rounding
    let (mut pos_off, mut uv_off) = (0usize, 0usize);
    let int = |b: &[u8], at: usize| i32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    for (i, (j, r)) in java_records.zip(rust_records).enumerate() {
        let mut bad = int(j, 0) != int(&r, 0);
        layer_mismatches += bad as usize;
        for c in 0..4 {
            let base = 4 + c * 23;
            for k in 0..5 {
                let d = (int(j, base + k * 4) - int(&r, base + k * 4)).abs();
                if d > 0 {
                    if k < 3 { pos_off += 1 } else { uv_off += 1 }
                }
                max_unit = max_unit.max(d);
                bad |= d > 1;
            }
            for k in 0..3 {
                let d = (j[base + 20 + k] as i32 - r[base + 20 + k] as i32).abs();
                max_colour = max_colour.max(d);
                bad |= d > 1;
            }
        }
        if bad && problems.len() < 6 {
            problems.push(format!("quad {i}: Java {}", describe(j)));
            problems.push(format!("quad {i}: Rust {}", describe(&r)));
        }
    }
    if problems.is_empty() {
        Ok(format!(
            "largest difference: position/uv {max_unit} units, colour {max_colour}; values off by one: {pos_off} positions, {uv_off} uvs"
        ))
    } else {
        problems.push(format!(
            "largest differences: position/uv {max_unit} units, colour {max_colour}, {layer_mismatches} layer mismatches"
        ));
        Err(problems)
    }
}

fn describe(r: &[u8]) -> String {
    let int = |at: usize| i32::from_le_bytes(r[at..at + 4].try_into().unwrap());
    let shader = int(0);
    let mut s = format!("layer {} grid {} solid {}:", shader / 2 / 64, shader / 2 % 64, shader & 1);
    for c in 0..4 {
        let b = 4 + c * 23;
        let f = |at: usize| int(at) as f32 / 4096.0;
        s += &format!(
            " ({:.4} {:.4} {:.4} uv {:.4} {:.4} rgb {} {} {})",
            f(b),
            f(b + 4),
            f(b + 8),
            f(b + 12),
            f(b + 16),
            r[b + 20],
            r[b + 21],
            r[b + 22]
        );
    }
    s
}

#[derive(Deserialize)]
struct EntitySpec {
    state: String,
    nbt: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct EntityReference {
    blocks: Vec<EntityBlock>,
    textures: JavaTextures,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EntityBlock {
    model_quads: usize,
    occludes: bool,
    solid: bool,
    records: Vec<String>,
}

/// "minecraft:oak_stairs[facing=east,half=top]" as a block state.
fn parse_state(s: &str) -> BlockState {
    let (name, props) = match s.split_once('[') {
        Some((name, rest)) => {
            let props = rest
                .trim_end_matches(']')
                .split(',')
                .filter_map(|kv| kv.split_once('='))
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
            (name, props)
        }
        None => (s, BTreeMap::new()),
    };
    BlockState::new(name, props)
}

/// JSON strings, numbers, lists and objects as NBT strings, ints, lists and compounds.
fn to_nbt(v: &serde_json::Value) -> Tag {
    match v {
        serde_json::Value::Object(o) => {
            let mut c = Compound::default();
            for (k, v) in o {
                c.put(k.clone(), to_nbt(v));
            }
            Tag::Compound(c)
        }
        serde_json::Value::Array(a) => Tag::List(a.iter().map(to_nbt).collect()),
        serde_json::Value::Number(n) => Tag::Int(n.as_i64().unwrap_or(0) as i32),
        other => Tag::String(other.as_str().unwrap_or_default().to_string()),
    }
}

/// A block-unit quad as a record (see `RECORD`), coloured with tint times shade.
fn model_record(q: &ModelQuad, java_layer: u16) -> Vec<u8> {
    let mut r = Vec::with_capacity(RECORD);
    let shader = (java_layer as i32 * 64 + q.grid as i32) * 2 + q.solid as i32;
    r.extend_from_slice(&shader.to_le_bytes());
    let rgb = [
        ((q.tint >> 16) & 255) as f32 / 255.0 * q.shade,
        ((q.tint >> 8) & 255) as f32 / 255.0 * q.shade,
        (q.tint & 255) as f32 / 255.0 * q.shade,
    ];
    for i in 0..4 {
        for k in 0..3 {
            r.extend_from_slice(&quant(q.pos[i * 3 + k]).to_le_bytes());
        }
        for k in 0..2 {
            r.extend_from_slice(&quant(q.uv[i * 2 + k]).to_le_bytes());
        }
        r.extend(rgb.map(encode_color));
    }
    r
}

fn from_hex(h: &str) -> Vec<u8> {
    (0..h.len()).step_by(2).filter_map(|k| u8::from_str_radix(h.get(k..k + 2)?, 16).ok()).collect()
}

/// Block entities and special models one block at a time, against `block_entities.json` (written by
/// `bench/EntityReference.java` from `block_entities_spec.json`): banners, heads, pots, books, end portals,
/// copper golem statues and other blocks the cached schematics don't contain.
fn entities(reference: &Path, root: &Path) -> i32 {
    let loaded: Result<(Vec<EntitySpec>, EntityReference), String> = read_json(&reference.join("block_entities_spec.json"))
        .and_then(|s| Ok((s, read_json(&reference.join("block_entities.json"))?)));
    let (spec, java) = match loaded {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let assets = match Assets::load("26.3", &root.join("cache")) {
        Ok(a) => Arc::new(a),
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let textures = Arc::new(Textures::new(assets.clone()));
    let models = BlockModels::new(assets.clone(), textures.clone());
    let entities = BlockEntities::new(assets.clone(), textures.clone(), Skins::new(root.join("cache").join("skins")));

    let mut failed = 0;
    for (s, j) in spec.iter().zip(&java.blocks) {
        let state = parse_state(&s.state);
        let nbt = s.nbt.as_ref().map(to_nbt);
        let nbt = match &nbt {
            Some(Tag::Compound(c)) => Some(c),
            _ => None,
        };
        let baked = models.get(&state);
        let mut quads: Vec<ModelQuad> = baked.quads.clone();
        if block_entities::draws(&state) {
            quads.extend(entities.quads(&state, nbt).iter().cloned());
        }
        let rust_ids: HashMap<u16, String> =
            textures.ids().into_iter().filter(|(_, l)| *l != 0).map(|(id, l)| (l, id)).collect();
        let to_java = |l: u16| {
            if l == 0 { 0 } else { rust_ids.get(&l).and_then(|id| java.textures.ids.get(id)).copied().unwrap_or(u16::MAX) }
        };
        let records: Vec<Vec<u8>> = quads.iter().map(|q| model_record(q, to_java(q.layer))).collect();
        let mut problems = Vec::new();
        if baked.quads.len() != j.model_quads || records.len() != j.records.len() {
            problems.push(format!(
                "quads: Java {} model + {} entity, Rust {} + {}",
                j.model_quads,
                j.records.len() - j.model_quads,
                baked.quads.len(),
                records.len() - baked.quads.len()
            ));
        }
        if baked.occludes != j.occludes || baked.solid != j.solid {
            problems.push(format!("flags: Java occludes {} solid {}, Rust {} {}", j.occludes, j.solid, baked.occludes, baked.solid));
        }
        let mut max = 0i64;
        let fields = |b: &[u8]| -> Vec<i64> {
            let int = |at: usize| i32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as i64;
            let mut v = vec![int(0)];
            for c in 0..4 {
                let base = 4 + c * 23;
                v.extend((0..5).map(|k| int(base + k * 4)));
                v.extend(b[base + 20..base + 23].iter().map(|&x| x as i64));
            }
            v
        };
        for (i, (a, b)) in j.records.iter().zip(&records).enumerate() {
            let (ja, rb) = (fields(&from_hex(a)), fields(b));
            if ja == rb {
                continue;
            }
            let d = ja.iter().zip(&rb).skip(1).map(|(x, y)| (x - y).abs()).max().unwrap_or(0);
            max = max.max(d);
            if ja[0] != rb[0] || d > 1 {
                problems.push(format!("quad {i}: Java {ja:?}"));
                problems.push(format!("quad {i}: Rust {rb:?}"));
                if problems.len() > 6 {
                    break;
                }
            }
        }
        if problems.is_empty() {
            println!("[check] entity {}: {} quads{}", s.state, records.len(), if max > 0 { " (within rounding)" } else { "" });
        } else {
            failed += 1;
            println!("[check] FAIL entity {}:", s.state);
            for p in problems {
                println!("    {p}");
            }
        }
    }
    println!("[check] entities: {} blocks, {failed} differ", spec.len());
    if failed == 0 { 0 } else { 1 }
}
