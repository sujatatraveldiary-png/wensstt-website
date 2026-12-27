//! Offline benchmarks that run without Discord, the Rust versions of `bench/Bench.java` and
//! `bench/MemBench.java`, printing the same `[timing]` and `[mem]` lines.

use std::path::Path;
use std::time::Instant;

use sha2::{Digest, Sha256};

use crate::engine::Engine;
use crate::memory::{mb, rss};
use crate::schematic::Schematic;
use crate::{info, ms};

/// Mesh cache size for the benchmarks, the same as the bot's default.
pub const MESH_CACHE_BYTES: usize = 64 << 20;

/// Renders every unique cached schematic, two passes, each at rotation 0 (new mesh) then 90 (cached mesh).
/// Run from the project root (it reads `cache/`).
pub fn bench(root: &Path, image_size: u32) -> Result<(), String> {
    let mut files: Vec<_> = std::fs::read_dir(root.join("cache/schematics"))
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    files.sort();
    let mut unique: Vec<Vec<u8>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for f in files {
        let bytes = std::fs::read(&f).map_err(|e| e.to_string())?;
        if seen.insert(Sha256::digest(&bytes).to_vec()) {
            unique.push(bytes);
        }
    }
    info!("[bench] {} unique schematics", unique.len());

    let t = Instant::now();
    let engine = Engine::start("26.3", &root.join("cache"), MESH_CACHE_BYTES);
    engine.wait_ready()?;
    info!("[bench] engine ready in {} ms", ms(t));

    for pass in 1..=2 {
        info!("[bench] ---- pass {pass} ----");
        for (n, bytes) in unique.iter().enumerate() {
            let key = format!("p{pass}-s{n}");
            let p = Instant::now();
            let s = Schematic::read(&bytes[..], u64::MAX).map_err(|e| e.to_string())?;
            info!(
                "[timing] parse {key}: {} ms ({} KB, {}x{}x{}, {} blocks)",
                ms(p),
                bytes.len() / 1024,
                s.size_x,
                s.size_y,
                s.size_z,
                s.block_count()
            );
            for rot in [0, 90] {
                engine.render_png(&key, &s, rot, image_size, None)?;
            }
        }
    }
    if let Some((now, peak)) = rss() {
        info!("[bench] process memory {} MB, peak {} MB", mb(now), mb(peak));
    }
    Ok(())
}

/// Memory for one schematic: process memory after each stage, then the peak.
pub fn membench(root: &Path, file: &Path, image_size: u32) -> Result<(), String> {
    report("start");
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    let engine = Engine::start("26.3", &root.join("cache"), MESH_CACHE_BYTES);
    let s = Schematic::read(&bytes[..], u64::MAX).map_err(|e| e.to_string())?;
    engine.materials(&s)?;
    info!(
        "[mem] schematic {}x{}x{} = {} volume, {} blocks, palette {}, file {} KB",
        s.size_x,
        s.size_y,
        s.size_z,
        s.volume(),
        s.block_count(),
        s.palette.len(),
        bytes.len() / 1024
    );
    report("engine ready + schematic parsed");

    let t = Instant::now();
    let png = engine.render_png("x", &s, 0, image_size, None)?;
    info!("[mem] render took {} ms, PNG {} KB", ms(t), png.len() / 1024);
    drop(png);
    report("after render (mesh cached)");

    let t = Instant::now();
    for rot in [90, 180, 270] {
        engine.render_png("x", &s, rot, image_size, None)?;
    }
    info!("[mem] 3 more rotations took {} ms", ms(t));
    report("after 4 rotations");

    // pre-render: finished pictures are served at once; a request during a pre-render stops it
    engine.forget_pictures();
    engine.prerender("x", vec![90, 270], image_size);
    std::thread::sleep(std::time::Duration::from_millis(3000));
    let t = Instant::now();
    engine.render_png("x", &s, 90, image_size, None)?;
    info!("[mem] rotation 90 after pre-render: {} ms", ms(t));
    engine.prerender("x", vec![180], image_size);
    std::thread::sleep(std::time::Duration::from_millis(20));
    let t = Instant::now();
    engine.render_png("x", &s, 0, image_size, None)?;
    info!("[mem] rotation 0 while a pre-render was running: {} ms", ms(t));
    report("after pre-renders");
    Ok(())
}

fn report(stage: &str) {
    match rss() {
        Some((now, peak)) => info!("[mem] {stage}: process memory {} MB, peak {} MB", mb(now), mb(peak)),
        None => info!("[mem] {stage}: (memory use not available on this system)"),
    }
}
