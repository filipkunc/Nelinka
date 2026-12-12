#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
bindgen="${WASM_BINDGEN:-wasm-bindgen}"
if ! command -v "$bindgen" >/dev/null; then
  echo 'Install the matching web tool: cargo install wasm-bindgen-cli --version 0.2.129 --locked' >&2
  exit 1
fi
npm run build --prefix web
cargo build --locked --release --target wasm32-unknown-unknown --bin nelinka
mkdir -p dist
# Remove only artifacts from the retired loader; preserve unrelated dist contents.
rm -f dist/nelinka.wasm dist/mq_js_bundle.js dist/sapp_jsutils.js dist/quad-url.js dist/LICENSE-egui-macroquad-MIT dist/LICENSE-quad-url-MIT
"$bindgen" --target web --out-dir dist --out-name nelinka target/wasm32-unknown-unknown/release/nelinka.wasm
gzip -9 -n -c dist/nelinka_bg.wasm > dist/nelinka_bg.wasm.gz
cp web/index.html web/generated/storage.js web/player.html web/generated/player.js web/player.css web/loader.js web/shared.css web/LICENSE-* dist/
cp assets/nelinka-actions.png assets/meadow-objects-v2.png assets/nelinka-bark.wav assets/AUDIO.txt dist/
cp web/THIRD_PARTY.md dist/
printf 'Built dist/. Serve with: python3 -m http.server 8080 --directory dist\n'
