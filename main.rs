//! render-engine: turns a Litematica `.litematic` schematic into an isometric picture, rendered on the CPU.
//! The rendering part of render-bot, without the Discord bot. Offline tools only.

mod bench;
mod engine;
mod log;
mod memory;
mod mesh;
mod minecraft;
mod picture;
mod raster;
mod refcheck;
mod schematic;

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use mesh::Mesher;
use minecraft::assets::Assets;
use minecraft::block_entities::BlockEntities;
use minecraft::models::BlockModels;
use minecraft::skins::Skins;
use minecraft::textures::Textures;

/// Milliseconds since `since`, for the `[timing]` lines in the log (truncated, like the Java version).
pub fn ms(since: Instant) -> u128 {
    since.elapsed().as_millis()
}

const USAGE: &str = "usage (run from a folder with cache/, where the Minecraft client jar is downloaded):
  render-engine bench [image size]                       every cached schematic, 2 passes
  render-engine membench <file.litematic> [image size]   memory per stage
  render-engine render <file.litematic> <rotation> <out.png> [image size] [raster options]
  render-engine refcheck <materials|mesh|entities|render> [reference dir] [project root] [raster options]
  render-engine diff <a.png> <b.png> <out.png>
  render-engine crop <out.png> x y w h scale <in.png>...
raster options: --samples 4|8, --no-cull, --no-prepass";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let size = |i: usize| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(2048);
    let fail = |r: Result<(), String>| {
        if let Err(e) = r {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    match args.get(1).map(String::as_str) {
        Some("bench") => fail(bench::bench(Path::new("."), size(2))),
        Some("membench") if args.len() >= 3 => fail(bench::membench(Path::new("."), Path::new(&args[2]), size(3))),
        Some("refcheck") => std::process::exit(refcheck::run(&args[2..])),
        Some("render") if args.len() >= 5 => fail(render_file(&args[2..])),
        Some("diff") if args.len() >= 5 => std::process::exit(refcheck::diff_files(&args[2], &args[3], &args[4])),
        Some("crop") if args.len() >= 9 => fail(crop(&args[2..])),
        Some("help" | "--help" | "-h") => println!("{USAGE}"),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}

/// Debugging aid: the same region of several PNGs side by side, enlarged, over grey.
/// Arguments: out.png x y w h scale in.png...
fn crop(args: &[String]) -> Result<(), String> {
    let n = |i: usize| args[i].parse::<usize>().map_err(|_| format!("bad number {}", args[i]));
    let (x, y, w, h, scale) = (n(1)?, n(2)?, n(3)?, n(4)?, n(5)?);
    let inputs = args[6..]
        .iter()
        .map(|p| std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| picture::decode_png(&b)))
        .collect::<Result<Vec<_>, _>>()?;
    let (ow, oh) = ((w * scale + 4) * inputs.len(), h * scale);
    let mut rgba = vec![0u8; ow * oh * 4];
    for (k, img) in inputs.iter().enumerate() {
        for oy in 0..oh {
            for ox in 0..w * scale {
                let (sx, sy) = (x + ox / scale, y + oy / scale);
                let p = if sx < img.width as usize && sy < img.height as usize {
                    let i = (sy * img.width as usize + sx) * 4;
                    let a = img.rgba[i + 3] as u32;
                    if std::env::var_os("RB_CROP_ALPHA").is_some() {
                        [a as u8, a as u8, a as u8, 255]
                    } else {
                        std::array::from_fn(|c| if c == 3 { 255 } else { ((img.rgba[i + c] as u32 * a + 128 * (255 - a)) / 255) as u8 })
                    }
                } else {
                    [255, 0, 255, 255]
                };
                let o = (oy * ow + k * (w * scale + 4) + ox) * 4;
                rgba[o..o + 4].copy_from_slice(&p);
            }
        }
    }
    let png = picture::encode_png(&raster::Picture { width: ow as u32, height: oh as u32, rgba }, png::Compression::Fast)?;
    std::fs::write(&args[0], png).map_err(|e| e.to_string())
}

/// Renders one schematic to a PNG without Discord, using `cache/` in the current folder.
fn render_file(args: &[String]) -> Result<(), String> {
    let rotation: i32 = args[1].parse().map_err(|_| "rotation should be 0, 90, 180 or 270")?;
    let size: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2048);
    let opts = refcheck::raster_options(args.get(3..).unwrap_or(&[]));
    let bytes = std::fs::read(&args[0]).map_err(|e| e.to_string())?;
    let t = Instant::now();
    let s = schematic::Schematic::read(&bytes[..], u64::MAX).map_err(|e| e.to_string())?;
    println!("[timing] parse: {} ms ({} KB)", ms(t), bytes.len() / 1024);

    let cache = Path::new("cache");
    let assets = Arc::new(Assets::load("26.3", cache)?);
    let textures = Arc::new(Textures::new(assets.clone()));
    let models = Arc::new(BlockModels::new(assets.clone(), textures.clone()));
    let entities = Arc::new(BlockEntities::new(assets, textures.clone(), Skins::new(cache.join("skins"))));
    let t = Instant::now();
    let mesh = Mesher::new(models, entities).build(&s);
    println!("[timing] mesh: {} ms ({} quads)", ms(t), mesh.quads());

    // RB_REPEAT=n draws n times and reports the fastest (timings on a busy PC vary a lot)
    let repeat: usize = std::env::var("RB_REPEAT").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let mut best = u128::MAX;
    let mut result = None;
    for _ in 0..repeat {
        let t = Instant::now();
        result = raster::render(&mesh, &textures.snapshot(), rotation, size, &opts);
        best = best.min(ms(t));
    }
    let (pic, timing) = result.expect("not cancelled");
    println!("[timing] raster {}x{}: fastest {best} ms of {repeat} ({timing:?})", pic.width, pic.height);
    let t = Instant::now();
    let png = picture::encode_png(&pic, png::Compression::Fast)?;
    println!("[timing] png: {} ms ({} KB)", ms(t), png.len() / 1024);
    std::fs::write(&args[2], png).map_err(|e| e.to_string())
}
