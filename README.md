# Nelinka — World Workshop

A new Rust game and integrated level editor. The first milestone is the authoring
loop: paint terrain, shape a textured platform, press **Tab** to play, and return
to exactly the same document, camera, selection and undo history.

This is a working foundation, not a replacement for the five-level browser game
yet. It lives independently of FilipKuncCom and IronJump. No runtime files are
loaded from either repository.

## Run

Install stable Rust (edition 2024), then from this directory:

```sh
cargo run --release
cargo run --release -- --play
```

The native editor uses Macroquad 0.4.16 / Miniquad, the same backend generation as
IronJump. OpenGL is required. Linux native rendering and browser WebGL are the
initial verification targets. Windows and macOS have not been tested.

`level.json` in the working directory is your saved document. Without a save,
the editor opens `levels/meadow.json`, embedded in the executable. Native saves
write a temporary file, sync it, then rename it into place. Use version control
or copy the JSON file to keep named levels. Loading is undoable.

## First five minutes

1. Select **Grass tile**, **Soil tile**, or a slope, then paint in the canvas.
   Right-drag erases. One stroke is one undo operation.
2. Select **Platform** and drag between two points. With **Select**, drag its
   body to move it or its endpoint handles to change its angle and length.
3. The inspector changes material, thickness and solid/one-way collision.
4. Place treats, a start flag and a home flag. Collect all treats to finish.
5. Press **Tab** to play from the start, or **F6** over the canvas to test from
   the cursor. **Tab** / **Esc** returns to editing. **R** restarts the snapshot.
6. **Save** / **Ctrl+S** saves the authored level, never the playtest state.

| Input | Action |
| --- | --- |
| V / B / E / P / C | Select / grass brush / erase / platform / treat |
| Middle mouse drag / wheel | Pan / zoom around the cursor |
| N / G / F3 | Toggle 16 px object snapping / tile grid / collision overlay |
| Ctrl+Z / Ctrl+Shift+Z or Ctrl+Y | Undo / redo |
| Ctrl+D / Delete | Duplicate / delete selected platform or treat |
| Ctrl+S / Ctrl+O | Save / load working document |
| Esc while dragging | Cancel the edit |
| Tab / F5 / F6 | Toggle play / restart from spawn / test from cursor |
| A,D or arrows / Space, W or Up | Move / jump (hold for a higher jump) |

Editor controls currently target desktop keyboard and mouse. Use a reasonably
wide window. Touch/gamepad input, accessibility beyond visible labels and keyboard
shortcuts, and a separate player-facing interface are later work.

## Rendering and physics

- A small original procedural texture atlas supplies grass, soil and wood.
  Terrain tiles and platform strips are real indexed, UV-mapped triangle meshes.
  Long platforms repeat their material at a fixed texture density instead of
  stretching one image across their length.
- Full and triangular slope tiles use the same geometry definitions for visuals
  and collision. Freeform platforms share their authored endpoints and depth.
- Nelinka is a subdivided textured mesh with landing squash. Platforms have a
  small visual landing bend. Cosmetic deformation does not change collision.
- The character uses fixed 120 Hz steps, small movement substeps, convex collision,
  downward ground snapping, coyote time and jump buffering. Static colliders are
  indexed into spatial bins. Rendering and input run at the display frame rate.
- Levels are versioned JSON with stable object IDs, bounded sizes and coordinate
  validation. Invalid edits roll back. A playtest owns an independent snapshot.

The physics is intentionally a small platformer controller, not a general rigid
body engine. Arbitrary concave polygons, moving solid bodies and deterministic
cross-architecture lockstep are not promised. Tile painting currently uses explicit
tiles; automatic terrain joining and external tileset import are not implemented.

## Build for the web

```sh
rustup target add wasm32-unknown-unknown
bash scripts/build-web.sh
python3 -m http.server 8080 --directory dist
```

Open `http://localhost:8080`. The same Rust editor and simulation run in WebAssembly.
The vendored loader and all paths are relative, so the output can later be served
at `/nelinka/`. There is no backend, CDN or cross-origin isolation requirement.
The preview includes the editor; this is not yet the production game interface.

Browser **Save** uses localStorage. **Export saved JSON** downloads that saved
document. **Import JSON**, followed by **Load** inside the editor, validates and
opens a file; Undo restores the previous document. Browser storage is local to an
origin and is not a backup. See `web/THIRD_PARTY.md` for the pinned loader and patch.

For eventual website integration, publish a versioned `dist/` artifact from this
repository and pin that artifact in FilipKuncCom's build. Keep the current game
in place until the new player build and campaign are ready. Do not replace the
website's source symlink with a machine-specific link to this checkout.

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --no-default-features
cargo build --release
bash scripts/build-web.sh
```

The core tests require no display or graphics context. They cover geometry,
malformed levels, editor transactions, isolated playtests, floor/wall/ceiling
collision, slope traversal, one-way platforms, variable jumps and repeatable input.

For browser interaction checks, serve `dist/` on port 8765 in another terminal:

```sh
python3 -m http.server 8765 --bind 127.0.0.1 --directory dist
# In a second terminal:
npm ci --prefix tools/web-tests
cd tools/web-tests
npx playwright install chromium
npm test
```

Set `NELINKA_URL` to test another address. These checks use a real WebGL canvas
and mouse/keyboard input, then inspect the saved level. They exercise paint
strokes, undo/redo, endpoint dragging, playtest isolation, persistence and invalid
loads. Screenshots are written to the ignored `screenshots/` directory.

`cargo run -- --screenshot /tmp/nelinka.png` captures the app's own native window
after a few frames and exits, for visual checks on a machine with a display.

## Source layout

| Module | Responsibility |
| --- | --- |
| `document.rs` | Versioned level data, validation and sample level |
| `geometry.rs` | Convex shapes, collision separation and UV strip tessellation |
| `editor.rs` | Document transactions, undo/redo and selection |
| `simulation.rs` | Compiled collision world and fixed-step gameplay |
| `app.rs` | Editor input, playtest lifecycle and interface |
| `render.rs` | OpenGL/WebGL textured meshes, character deformation and drawing |
| `storage.rs` | Native atomic JSON save and bounded browser storage bridge |

Near-term extensions: external tilesets and terrain brushes, reusable object
prefabs, rectangle selection and multi-object transforms, mesh caching for larger
levels, moving platforms, authored deformation, enemies, audio and campaign flow.

Character art is reused from the owner's existing Nelinka project; its provenance
is retained in `assets/PROVENANCE.txt`. Noto Sans and the vendored loader retain
their upstream licenses. See `assets/CREDITS.md`.
