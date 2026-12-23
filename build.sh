#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
cargo test --locked --lib
cargo test --locked --manifest-path cli/Cargo.toml
cargo build --locked --release --manifest-path cli/Cargo.toml
cargo build --locked --target wasm32-wasip2 --release
mkdir -p dist
cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip2/release/oi_tab.wasm" dist/plugin.wasm
openidea-plugin check .
