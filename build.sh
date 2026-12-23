#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
cargo test --locked --lib
cargo test --locked --manifest-path cli/Cargo.toml
cargo build --locked --release --manifest-path cli/Cargo.toml
mkdir -p dist
cp "${CARGO_TARGET_DIR:-cli/target}/release/oi" dist/oi-linux-x86_64
file dist/oi-linux-x86_64 | grep -q "ELF 64-bit.*x86-64"
cargo build --locked --target wasm32-wasip2 --release
cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip2/release/oi_tab.wasm" dist/plugin.wasm
openidea-plugin check .
