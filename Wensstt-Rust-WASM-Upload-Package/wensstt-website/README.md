# Wensstt Website + Rust/WASM Schematic Renderer

This package contains the Wensstt static website and the Rust renderer source used for browser-side schematic rendering.

## Important: WASM build output

The browser integration expects the generated package at `wensstt-website/wasm/pkg/`. That package is produced from the Rust project; it is not checked in as a precompiled binary in this archive. The current build environment did not have Rust/Cargo installed and could not reach the package repositories, so a successful `.wasm` compile could not be verified here.

## Build the renderer

From the extracted project root (the folder containing `render-engine/` and `wensstt-website/`), run:

```bash
cd wensstt-website
./scripts/build-wasm.sh
```

This builds the `render-engine` crate for `wasm32-unknown-unknown` using `wasm-pack`, outputting the browser module to `wensstt-website/wasm/pkg/`.

## Browser behaviour

- `.litematic` data is fetched from `assets/schematics/`.
- The browser downloads the Minecraft client JAR from Mojang and passes it into Rust/WASM.
- Rust parses the schematic, resolves Minecraft block models and textures, builds the mesh, rasterizes an isometric PNG on the CPU, and returns it to the page.
- Rotate buttons request the four supported orthographic views (0°, 90°, 180°, 270°).
- Player-head skins are omitted in the WASM build.

The Rust renderer currently produces textured isometric PNG views, not a continuously orbiting WebGL scene. A later stage would be needed for free-angle 3D camera movement and interactive layer slicing.

## Hosting

Deploy the `wensstt-website/` directory as a static site after the WASM package has been generated. No Python or local server is required for visitors once the site is hosted over HTTPS.
