# Nelinka — World Workshop

A new Rust game and integrated level editor. The first milestone is the authoring
loop: draw terrain, reshape it with three handles, press **Tab** to play, and return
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

1. Drag **Grass shape**, **Soil shape**, or **Wood shape** to draw a block.
   A click places a default size. **Ramp up/down 27 deg** draws a gentle slope;
   these are presets for the same terrain shape, with no separate tile system.
2. Placement switches to **Select**. Drag the body to move it, the two round
   endpoints to change its length and slope, or the square handle below the
   middle to change its thickness. Press **V** to select any existing shape.
   **Delete** / **Backspace**, the inspector's **Delete** button, **Erase** / **E**,
   and right-drag all remove whole shapes. Each drag is one undo operation.
3. The inspector changes material, thickness and solid/one-way collision.
   Wood defaults to one-way; grass and soil default to solid. Any shape can use
   any material or collision setting, including slopes.
4. Place treats, a start flag and a home flag. Collect all treats to finish.
5. Press **Tab** to play from the start, or **F6** over the canvas to test from
   the cursor. **Tab** / **Esc** returns to editing. **R** restarts the snapshot.
6. **Save** / **Ctrl+S** saves the authored level, never the playtest state.

| Input | Action |
| --- | --- |
| V / B / E / P / C | Select / grass shape / erase / wood shape / treat |
| Middle mouse drag / wheel | Pan in editor / zoom (editor and play) |
| N / G / F3 | Toggle 16 px snapping / reference grid / collision overlay |
| Ctrl+Z / Ctrl+Shift+Z or Ctrl+Y | Undo / redo |
| Ctrl+D / Delete | Duplicate / delete selected shape or treat |
| Ctrl+S / Ctrl+O | Save / load working document |
| Esc while dragging | Cancel the edit |
| Tab / F5 / F6 | Toggle play / restart from spawn / test from cursor |
| A,D or arrows / Space, W or Up | Move / jump (hold for a higher jump) |

The editor starts at 140% near the spawn, and play at 150%. Wheel zoom is
independent in each mode; returning from play preserves the editor camera.
The play camera keeps its look-ahead proportional to the available canvas width.
Horizontal travel follows immediately, so stopping in midair does not make Nelinka
slide backward while the camera catches up. Turns and vertical tracking still ease;
respawn and restart reset the camera directly to the new position. Vertical
tracking adapts to fall speed and available screen height to keep Nelinka visible.

Editor controls currently target desktop keyboard and mouse. Use a reasonably
wide window. Touch/gamepad input, accessibility beyond visible labels and keyboard
shortcuts, and a separate player-facing interface are later work.

## Rendering and physics

- A painted meadow atlas supplies grass, soil and wood. Pixel regions live in
  `assets/meadow-atlas.json`. All terrain uses indexed UV-mapped triangle meshes
  at two source pixels per world unit in both axes. Resizing reveals more of the
  texture instead of stretching it. Soil aligns in world space across neighboring
  and overlapping shapes; wood uses an orthonormal frame along its slope.
  Clipped, mirrored repeats keep sampling inside the atlas material region.
  Grass caps blend into the soil and only exposed top edges receive vegetation.
- A painted stream backdrop moves in parallax. Separate grass, flower, reed,
  fern and stone sprites follow exposed terrain edges, with subtle wind motion.
  Decoration is deterministic and cosmetic, including the distant stream;
  it does not add colliders or change the level document.
- The eight-pose walk uses a fixed scale and aligned foot baseline. Its stride
  follows actual grounded travel, pauses in the air and against walls, and
  resumes without switching to a differently sized standing sprite.
- Every terrain shape uses the same endpoints and thickness for visuals and
  collision. The grid is only a guide. Top contacts resolve vertically before
  wall contacts, preserving horizontal speed and ground contact across slope
  seams in either direction. The puppy mesh tilts toward its supporting surface
  cosmetically.
- Nelinka is a subdivided textured mesh with landing squash. Ordinary terrain
  stays rigid on landing. Bending is reserved for future springy objects such as
  mushroom trampolines and flower leaves. Cosmetic deformation does not change
  collision.
- The character uses fixed 120 Hz steps, small movement substeps, convex collision,
  downward ground snapping, coyote time and jump buffering. Static colliders are
  indexed into spatial bins. Rendering and input run at the display frame rate.
  The puppy and camera share a pose interpolated between physics steps, including
  visual feet, slope angle and animation timing. This adds at most one physics step
  (8.3 ms) of display latency and avoids alternating backward/forward frames on
  144–360 Hz monitors. Teleports reset both interpolation endpoints.
- Levels are versioned JSON with stable object IDs, bounded sizes and coordinate
  validation. Invalid edits roll back. A playtest owns an independent snapshot.
  Version 2 stores terrain in one `surfaces` collection. This intentionally resets
  the prototype format: version 1 files are rejected rather than migrated, and
  browser saves use a new storage key.

The physics is intentionally a small platformer controller, not a general rigid
body engine. Arbitrary concave polygons, moving solid bodies and deterministic
cross-architecture lockstep are not promised. External tileset import is not
implemented.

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
collision, slope traversal, one-way platforms, variable jumps, repeatable input,
grounded walk timing / sprite registration, slope speed in both directions,
object erasing with undo, thickness handles, constant texture density across
slopes and depths, exposed grass edges, the unified level format, falling-camera
stability at 30/60/144 FPS, continuous falling at 144/165/240/360 Hz, and immediate
camera/interpolation reset after respawn.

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
and mouse/keyboard input, then inspect the saved level. They exercise shape
creation, undo/redo, body/endpoint/thickness dragging, playtest isolation, persistence and invalid
loads, and stopping play before/after completing a level. Screenshots are written
to the ignored `screenshots/` directory.

For a visual review of the painted meadow and walking in both directions:

```sh
node tools/web-tests/art-review.cjs
node tools/web-tests/terrain-review.cjs
node tools/web-tests/fall-review.cjs
```

This uses the same locally served build and writes `meadow-stream.png`,
`meadow-editor.png`, `slope-up.png`, `slope-down.png`, and `walk-review.webm`
to `screenshots/`. The walk fixture
is flat so the cycle can be reviewed separately from slope collisions. The terrain
review compares thin and deep angled wood shapes and captures the third handle
before and after resizing in `terrain-handles.png` and `terrain-resized.png`.
The fall review records walking off an edge, releasing movement, falling, respawning
and restarting in `fall-review.webm`.

`cargo run -- --screenshot /tmp/nelinka.png` captures the app's own native window
after a few frames and exits, for visual checks on a machine with a display.

## Source layout

| Module | Responsibility |
| --- | --- |
| `document.rs` | Versioned level data, validation and sample level |
| `geometry.rs` | Convex shapes, collision separation, texture clipping and exposed edges |
| `editor.rs` | Document transactions, undo/redo and selection |
| `simulation.rs` | Compiled collision world and fixed-step gameplay |
| `app.rs` | Editor input, playtest lifecycle and interface |
| `render.rs` | OpenGL/WebGL textured meshes, character deformation and drawing |
| `scenery.rs` | Painted panorama, atlas regions and surface vegetation |
| `animation.rs` | GPU-independent walk registration and stride sampling |
| `camera.rs` | Play camera follow and teleport handling without a graphics context |
| `presentation.rs` | Shared interpolated pose for the camera and character rendering |
| `storage.rs` | Native atomic JSON save and bounded browser storage bridge |

Near-term extensions: external tilesets and terrain brushes, reusable object
prefabs, rectangle selection and multi-object transforms, mesh caching for larger
levels, moving platforms, authored deformation, enemies, audio and campaign flow.

The original character art remains in `assets/` with `PROVENANCE.txt` intact.
The meadow art pass and revised walk sheet were generated for this project;
inputs and complete prompts are retained in `assets/MEADOW-PROVENANCE.txt`. Noto Sans and the vendored loader retain
their upstream licenses. See `assets/CREDITS.md`.
