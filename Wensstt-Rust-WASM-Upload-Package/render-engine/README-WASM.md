# Browser/WASM port notes

The `lib.rs` entry point exposes `render_litematic(schematic_bytes, client_jar_bytes, rotation, image_size) -> PNG bytes` via wasm-bindgen. Browser builds use a byte-backed ZIP reader (`Assets::from_bytes`) and sequential raster tiles (no Rayon thread pool). Player skin lookups are disabled in the browser build. The native CLI remains in `main.rs`.

The target-specific `wasm-bindgen` dependency and native-only `ureq`, `sha1`, and `rayon` dependencies are declared in Cargo.toml.
