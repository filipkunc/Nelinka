# Browser runtime

The browser build uses wgpu 29.0.4 and egui/eframe 0.34.3 (MIT/Apache-2.0),
compiled from the versions pinned in Cargo.lock. Its JavaScript glue is generated
by wasm-bindgen-cli 0.2.129, matching the Rust wasm-bindgen dependency.

Upstream projects:
- https://github.com/gfx-rs/wgpu
- https://github.com/emilk/egui
- https://github.com/wasm-bindgen/wasm-bindgen

The retired Macroquad/Miniquad loader, plugins and patched egui adapter are no
longer distributed. Browser storage uses a typed wasm-bindgen bridge, and audio
uses the browser WebAudio API. No external CDN or network service is required.

Original puppy art, fonts and sound provenance remain in the existing assets
notices; this renderer change does not relicense them.

## tiny-skia and tiny-skia-path 0.11.4

The sprite painter uses these crates under the following license.

Copyright (c) 2011 Google Inc. All rights reserved.
Copyright (c) 2020 Yevhenii Reizner All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

  * Redistributions of source code must retain the above copyright
    notice, this list of conditions and the following disclaimer.

  * Redistributions in binary form must reproduce the above copyright
    notice, this list of conditions and the following disclaimer in
    the documentation and/or other materials provided with the
    distribution.

  * Neither the name of the copyright holder nor the names of its
    contributors may be used to endorse or promote products derived
    from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
