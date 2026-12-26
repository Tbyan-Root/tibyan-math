#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --target wasm32-unknown-unknown --lib
cp index.html web/index.html
cp target/wasm32-unknown-unknown/release/tibyan.wasm web/tibyan.wasm
ls -lh web/
