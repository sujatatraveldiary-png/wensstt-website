#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../render-engine"
rustup target add wasm32-unknown-unknown
cargo install wasm-pack --locked
wasm-pack build --release --target web --out-dir ../wensstt-website/wasm/pkg
