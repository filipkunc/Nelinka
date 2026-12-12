#!/usr/bin/env bash
# Standalone diagram bundle. Copy its contents together to the article and
# update the pinned source links when the game revision changes.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release --no-default-features --target wasm32-unknown-unknown --example lamp
out=target/lamp
mkdir -p "$out/code"
cp target/wasm32-unknown-unknown/release/examples/lamp.wasm assets/shaders/light.wgsl "$out/"
python3 - "$out/code" <<'PY'
from pathlib import Path
from textwrap import dedent
import sys

def excerpt(source, first, last, name):
    lines = Path(source).read_text().splitlines()
    start = next(i for i, line in enumerate(lines) if line.strip().startswith(first))
    end = next(i for i in range(start, len(lines)) if lines[i].strip() == last)
    Path(sys.argv[1], name).write_text(dedent('\n'.join(lines[start:end+1])) + '\n')
    print(f'{name}: {source}#L{start+1}-L{end+1}')

excerpt('src/lighting.rs', 'let scale = 1. + LIGHT_RADIUS', '}', 'lighting.rs')
excerpt('src/render/lighting.rs', 'for triangle in lighting::project', '}', 'mask.rs')
PY
cargo run --quiet --locked --no-default-features --example paw_contacts > "$out/paw-contacts.json"
cargo run --quiet --locked --no-default-features --example export_rig
cargo build --locked --release --no-default-features --features pose-preview --target wasm32-unknown-unknown --example pose
cp target/wasm32-unknown-unknown/release/examples/pose.wasm "$out/"
