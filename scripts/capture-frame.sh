#!/usr/bin/env bash
# Launch a bounded, visible game run with Vulkan markers and GPU timing.
set -euo pipefail
cd "$(dirname "$0")/.."
nsys_bin="${NSYS:-nsys}"
if ! command -v "$nsys_bin" >/dev/null 2>&1; then
    if [[ -x /usr/local/cuda/bin/nsys ]]; then
        nsys_bin=/usr/local/cuda/bin/nsys
    else
        echo 'Nsight Systems is required. Install it or set NSYS to its executable.' >&2
        exit 1
    fi
fi
cargo build --locked --release --bin nelinka
mkdir -p captures
capture="captures/nelinka-$(date +%Y%m%d-%H%M%S)-$$"
WGPU_DEBUG=1 "$nsys_bin" profile --trace=vulkan,vulkan-annotations \
    --sample=none --cpuctxsw=none -o "$capture" \
    target/release/nelinka --frames "${CAPTURE_FRAMES:-600}" "$@"
echo "Open $capture.nsys-rep in Nsight Systems."
