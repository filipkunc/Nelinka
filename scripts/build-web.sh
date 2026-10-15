#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release --target wasm32-unknown-unknown
mkdir -p dist
cp target/wasm32-unknown-unknown/release/nelinka.wasm dist/nelinka.wasm
cp web/index.html web/mq_js_bundle.js web/storage.js web/player.html web/player.js web/player.css web/LICENSE-* dist/
cp assets/nelinka-bark.wav assets/AUDIO.txt dist/
printf 'Built dist/. Serve with: python3 -m http.server 8080 --directory dist\n'
