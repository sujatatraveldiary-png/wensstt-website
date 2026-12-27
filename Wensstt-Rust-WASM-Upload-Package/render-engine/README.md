# render-engine

The rendering part of render-bot, without the Discord bot: reads a Litematica `.litematic` schematic and
draws an isometric PNG on the CPU (no GPU needed).

## Pipeline

- `src/schematic/`: `.litematic` reading (NBT, block states, size limit)
- `src/minecraft/`: data from the official client jar, downloaded into `cache/minecraft/<version>/client.jar`
  (assets, textures, block models, block entities drawn in code, player skins, tints, material lists)
- `src/mesh/`: schematic to quads (blocks, fluids, block entities)
- `src/raster/`: the CPU rasterizer (camera, texture sampling with mipmaps, multisampling, alpha to coverage)
- `src/engine.rs`: render engine (mesh cache, rotations, PNG, shrinking big pictures under an upload limit)
- `src/picture.rs`: PNG encode/decode
- `src/bench.rs`, `src/memory.rs`, `src/refcheck.rs`: benchmarks and checks against the Java reference data
  (the reference data itself is not included)
- `src/log.rs`: console output, optionally copied to a log file

## Build and run

```
cargo build --release
target/release/render-engine render <file.litematic> <0|90|180|270> <out.png> [image size]
```

Run it from a folder where it may create `cache/`; the first run downloads the Minecraft client jar there.
`render-engine help` lists the other tools (bench, membench, refcheck, diff, crop).

`THIRD_PARTY_NOTICES.txt` covers code ported from deepslate (copper golem statue shapes).
