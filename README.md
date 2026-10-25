# Nelinka — adventures and World Workshop

A new Rust game and integrated level editor. The first milestone is the authoring
loop: draw terrain, reshape it with three handles, press **Tab** to play, and return
to exactly the same document, camera, selection and undo history.

The original game's enemy and object types are available in the editor, with an
Objects tour level. The five original adventures are recreated as standalone
levels, with campaign progression, checkpoint saves, touch controls and the
original recorded bark in the browser. It lives independently of FilipKuncCom and IronJump. No runtime files are
loaded from either repository.

## Run

Install stable Rust (edition 2024), then from this directory:

```sh
cargo run --release
cargo run --release -- --play
cargo run --release -- --campaign
```

In VS Code, select **Nelinka: Editor (Release)** in Run and Debug for normal
editing. It builds the optimized binary and launches without the debugger.
The debug configurations remain available for breakpoints. From a terminal,
`cargo run --release` starts the same optimized editor.

The editor and campaign use wgpu 29 with egui/eframe 0.34.3 on native platforms
and in the browser. Linux Vulkan on NVIDIA and browser WebGPU/WebGL2 are the verification
targets. Windows and macOS have not been tested. Native audio uses rodio; browser
audio uses WebAudio. On Linux, building requires ALSA development headers
(`alsa-lib-devel` on Fedora, `libasound2-dev` on Debian/Ubuntu).

The native editor opens a legacy `level.json` save if present, otherwise a sample
level. Use the explorer to open named levels from `levels/`, or **Level → Open
folder** for another workspace. Each tab saves to its own file; **Save As** gives
an untitled level a filename. Native saves use a synced temporary file and atomic
publication. The browser workshop keeps its separate local-storage save.

## First five minutes

1. The left palette shows the actual game artwork beside each object name.
   Search or filter by category, then drag an entry onto the level to place it.
   On the canvas, the drag preview shows the actual size and snapped position
   at the current zoom; dropping commits that placement as one undo operation.
   Alternatively choose **Grass**, **Soil** or **Rock**, then drag on the canvas to draw a block.
   Choose **Wood branch** (**P**) and drag from root to tip to draw an angled limb.
   With **Snap** enabled, new limbs attach to nearby branch ends, edges, or trunk sides:
   join several limbs into a forked tree that Nelinka can jump through and land on.
   Branches start 24 units thick; use the square handle to make thicker boughs.
   Choose **Tree trunk** to plant an upright trunk at its base, or drag a rectangle
   for a custom width and height. Tall wood gets vertical bark grain.
   Choose **Tree** and click at ground level (or drag it from the palette) to plant
   a trunk with four main branches. Each piece can be selected and reshaped;
   **P** adds more limbs, snapping to either side of the trunk. Placement is one
   undo step. Trunks default to one-way so Nelinka can pass in front of them;
   choose **Collision → Solid** in the inspector for a solid trunk.
   Bark, knots and small leafy twigs follow the limb; the twigs are decorative,
   while the main branch's top edge is the landing surface. Ground grass continues
   in front of overlapping wood, blending the trunk into the meadow.
   A click places a default size. **Ramp up/down** draws a gentle slope;
   these are presets for the same terrain shape, with no separate tile system.
2. Placement switches to **Select**. Drag the body to move it, the two round
   endpoints to change its length and slope, or the square handle below the
   middle to change its thickness. Press **V** to select any existing shape.
   **Delete** / **Backspace**, the inspector's **Delete** button, **Erase** / **E**,
   and right-click opens the selection command menu. Each drag is one undo operation.
3. The inspector changes material, thickness and solid/one-way collision.
   Use **Collision → Top only** for upper banks with a path underneath: the dog can stand on top, drop with Down, and walk beneath them. Keep the lower path **Solid**. Thickness on a Top only surface affects its appearance, not side or underside collision.
   Wood defaults to Top only; grass and soil default to Solid. Any shape can use
   any material or collision setting, including slopes.
4. Place biscuit treats, a start flag and a home doghouse. Collect all treats to finish.
   The same searchable palette contains all enemies and interactive objects.
   Click a type, then click the canvas. Adjust the selected object's settings in
   the inspector. **Level → Objects tour** opens an example in a new native tab (in the browser,
   Undo restores your prior level).
   Levels with ducklings use the original rescue objective: rescue every duckling
   and reach home; treats and secrets are optional.
5. Press **Tab** to play from the start, or **F6** over the canvas to test from
   the cursor. **Tab** / **Esc** returns to editing. **R** restarts the snapshot.
6. **Save** / **Ctrl+S** saves the authored level, never the playtest state.

| Input | Action |
| --- | --- |
| V / B / E / P / C | Select / grass shape / erase / wood branch / treat |
| Right-click an item | Select it and open its command menu |
| Middle mouse drag / wheel | Pan in editor / zoom (editor and play) |
| N / G / F3 | Toggle 16 px snapping / reference grid / collision overlay |
| Ctrl+Z / Ctrl+Shift+Z or Ctrl+Y | Undo / redo |
| Ctrl+D / Delete | Duplicate / delete selected shape, object or treat |
| Ctrl+Shift+] / Ctrl+Shift+[ | Bring selected item to front / send to back |
| Ctrl+S / Ctrl+O | Save / browse native levels (load browser save) |
| Esc while dragging | Cancel the edit |
| Tab / F5 / F6 | Toggle play / restart from spawn / test from cursor |
| A,D or ← → / Space, W or ↑ / ↓ / E | Move / jump (hold for a higher jump) / drop through a one-way platform / bark in play |

Save, Open (Load in the browser), Undo, Redo and Play live in the top toolbar; Select, Erase, Snap,
Grid and Collision sit below them, along with **Duplicate**, **Delete**, **Bring to front**,
and **Send to back**. On narrow windows these actions are grouped under **Edit selection**.
Right-click an item for the same commands with keyboard shortcuts, plus Properties,
Undo/Redo and Test here. Right-clicking empty space opens the menu without changing
the level; Escape or clicking outside dismisses it. The inspector starts hidden to leave more
room for the level; toggle **Inspector** in the toolbar to open it. The palette
scrolls independently of canvas zoom. Inspector numbers can
be dragged or typed, and a drag is one undo transaction. Search and text fields
capture keyboard input so typing does not activate editing shortcuts. Sign text
is staged until Apply/Enter; Cancel/Esc leaves the document unchanged.

The editor starts at 140% near the spawn, and play at 150%. Wheel zoom is
independent in each mode; returning from play preserves the editor camera.
The play camera keeps its look-ahead proportional to the available canvas width.
Horizontal travel follows immediately, so stopping in midair does not make Nelinka
slide backward while the camera catches up. Turns and vertical tracking still ease;
respawn and restart reset the camera directly to the new position. Vertical
tracking adapts to fall speed and available screen height to keep Nelinka visible.

Editor controls currently target desktop keyboard and mouse. Use a reasonably
wide window. The separate browser campaign supports keyboard and multi-touch controls,
accessible HTML menus, pause on focus loss, and local progress. Gamepad input
is not implemented.

## Underground exploration

**Level → Burrow adventure** opens a playable underground example with a
sloping entrance, solid ceilings, rock shelves, two checkpoints, three ducklings, a key gate, a waterfall pool and
an optional secret before the climb home. Press **Tab** to explore it.

The terrain palette includes **Rock** and **Cave backdrop**. Rock uses the same
shape handles and collision as other terrain, with a cool mineral tint and stone
footsteps. Drag a cave backdrop to size a dark rear wall; it starts behind the
terrain and never blocks movement. Its handles and inspector resize it, and
painting, resizing and moving remain undoable. Build tunnels with separate solid
floors and roofs; leave enough space for the dog between them. Top-only shelves
allow jumping from below and dropping with Down.

Cave rear walls have irregular rock strata, and the example's hanging formations
use real solid sloped terrain. Choose **Mine lamp** in the palette and click its
ceiling attachment point to hang a caged lantern. Its warm glow is steady;
lamps do not block movement. Their light now warms the dog and nearby objects,
with soft dynamic shadows from terrain, Nelinka, creatures and props. Each light
uses a 4,096-direction shadow map, with ray tests restricted to each caster’s
angular bounds. A deterministic 33-tap GPU filter resolves soft shadow edges
into a cached **256 × 256 light texture**, rather than filtering at every screen
pixel. The final scene samples that texture once per lamp with bilinear filtering.
A pair of linear CPU scans calculates conservative depth bounds to skip filtering
in fully lit or shadowed regions, using reusable packed scratch storage. Mask
passes share the scene command buffer and submission on Vulkan/WebGPU. WebGL
keeps immediate mask submissions, which perform better in the software-renderer
comparison. Native depth uploads reuse the staging pool.
Per-caster caches retain ray intersections for stationary props; changed shapes
rasterize each edge only across its angular span. Per-lamp caches reuse static
terrain maps and resolve light textures only when
nearby geometry or the emitter changes. Pan, zoom, resize and display pixel
density do not increase the shadow-filter resolution or invalidate the cache.
Each updated lamp filters at most 65,536 texels; the fixed resolution slightly
softens very fine shadow details at large zoom. There is no temporal downsampling.
This replaces the coarse, seven-ray light grid
that could pulse during movement. There is no temporal jitter or history blur;
other lamps can fill a shadow. Terrain uses the authored geometry, while sprites
use simplified
silhouettes following their rendered position, facing and slope. Lighting is
cosmetic and never changes collision or the saved document. Light fields are
culled to the viewport and nearby casters. To measure shadow-map construction
cost without a window, run
`cargo test --release --no-default-features --test lighting -- --ignored --nocapture`;
this reports full-rebuild and cached stationary/moving CPU costs, including depth
packing and filter bounds for cached updates, not whole-frame or GPU filtering time. With the
release web build served locally, `node tools/web-tests/lighting-cost.cjs` compares
unlit gameplay, cached static lighting, and moving-player frame cadence under
SwiftShader WebGL. Pass `--webgpu` to require a real WebGPU device (also using
SwiftShader). For a matched comparison, serve a saved baseline on another port,
set `NELINKA_BASELINE_URL` and `NELINKA_URL`, and use `NELINKA_REPEATS=2` to reverse
the run order on the second pass. `NELINKA_DPR=2` tests high pixel density. Keep
other browser tests and builds idle during measurements. These are software-rendered
whole-frame timings, not hardware GPU timings or an FPS guarantee.

Before the subsequent per-caster cache, linear bounds and submission optimizations,
a matched 1440 × 944, DPR 1 SwiftShader WebGL comparison
against source `ac2998f` (two runs in reversed order, 30 warm-up frames and 120
measured frames per scene, on 2026-10-25) produced these mean frame times:

| Scene | Previous screen-space filter | Cached light textures + angular culling |
| --- | ---: | ---: |
| Unlit gameplay control | 39.44 ms | 39.37 ms |
| Static cave in editor | 79.72 ms | 51.60 ms |
| Moving player in cave | 78.40 ms | 54.03 ms |

These are whole-frame software-renderer comparisons, not isolated shadow GPU
times. The static and moving scenes use different editor/play cameras; compare
each row across builds. The probe removes the nearby frog to prevent respawns
from changing the scene during a measurement.

A separate DPR 2 SwiftShader WebGPU run (verified 2880-pixel canvas width,
90 measured frames per scene) gave 274.25 → 129.44 ms for the static cave and
275.73 → 132.59 ms for the moving player; the unlit control stayed at
106.29 → 105.74 ms. This comparison uses a different backend and pixel density
from the table above, so it is not a WebGL-versus-WebGPU performance ranking.


The subsequent CPU/GPU optimization has an opt-in hardware probe:
`cargo test --release --bin nelinka hardware_lighting_cost -- --ignored --nocapture`.
It requires native Vulkan timestamp support and rejects CPU adapters. It uses the
burrow's three lamps, actual production pipelines, a moving puppy near the lamps,
50 warm-up frames and 300 measured frames. CPU time covers cache updates, packing,
command recording and submission; silhouette construction is outside the interval.
GPU timestamps include texture copies, mask resolves and composition.
The empty render provides a baseline. GPU readback/wait is outside the CPU timer.



On an RTX 5070 Ti (Vulkan, driver 615.78.08), the final implementation measured:

| Physical target | CPU empty / moving median | GPU empty / moving median | Added CPU / GPU median |
| --- | ---: | ---: | ---: |
| 1440 × 900 | 0.0257 / 0.1209 ms | 0.0053 / 0.0506 ms | 0.0952 / 0.0453 ms |
| 2880 × 1800 | 0.0264 / 0.1211 ms | 0.0056 / 0.0648 ms | 0.0947 / 0.0592 ms |

Moving-pass p95 CPU/GPU times were 0.1447/0.0539 ms at 1× and
0.1594/0.0684 ms at 2×. Median overhead is below 0.1 ms on each processor,
but this is not a worst-case guarantee or a browser measurement. CPU/GPU work can
overlap; these separate timings do not establish an end-to-end frame-time delta.
The isolated probe excludes the rest of the scene and browser presentation.


A matched SwiftShader WebGL check against the earlier cached-light-texture build
(1440 × 944, two reversed-order runs, 120 measured frames per scene) gave moving
mean frame times of 54.65 → 54.93 ms; both medians were 50 ms. This is essentially
the previous cadence, not a demonstrated browser frame-time improvement.
Batching mask submissions had regressed this path by about 4%, so WebGL retains
immediate mask submissions. Hardware browser profiling is still needed before
claiming sub-0.1 ms end-to-end browser overhead.


The filtering approach follows the shadow-map/PCF family described in
[Godot's 2D lighting documentation](https://docs.godotengine.org/en/stable/tutorials/2d/2d_lights_and_shadows.html).
The implementation here is local Rust/WGSL and does not add an engine dependency.

Version 7 adds mine lamps and migrates version 6 saves unchanged.
Version 6 adds rock and cave backdrops. Version 2–5 documents migrate while
preserving their geometry and IDs. The original artwork remains unchanged.

## UI and renderer direction

The palette and direct placement workflow take inspiration from
[MacRubyGame](https://github.com/filipkunc/mac-ruby-game); no code or art from
that project is included. Palette thumbnails are cached renders of Nelinka's
own terrain, character and object drawing routines.

Both entry points now use the same command-recording drawing interface and wgpu
backend. Eframe owns window/input integration and egui submission. Scene rendering
stays separate from UI painting, with GPU-rendered palette thumbnails. The native
editor retains its workspace and save dialogs; the browser campaign retains its
HTML menus and touch controls.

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
- The eight-pose walk (`assets/nelinka-walk-v3.png`) has distinct hind-leg contact,
  push-back and lifted recovery poses, with a fixed scale and aligned foot baseline. Its stride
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
  Version 4 adds decorative waterfalls and a thicker default moving log. Version 3
  saves migrate automatically (custom log thicknesses are preserved). Version 2
  documents gain the `objects` collection automatically,
  preserving geometry, IDs and their treat objective; version 1 remains unsupported.
  The existing browser storage key is retained so previous saves still load.

The physics is intentionally a small platformer controller, not a general rigid
body engine. Arbitrary concave polygons, general moving solid bodies and deterministic
cross-architecture lockstep are not promised. External tileset import is not
implemented.

The inspector’s **Drawing order** commands move a selected terrain shape, object,
or treat in front of or behind the other authored items. Grass and decorations
move with their terrain. Picking follows that order; undo/redo and saved levels
preserve it. Visual ordering does not change collision or patrol paths. The dog
and home remain visible above authored layers. Version 5 adds optional visual
layers and migrates version 2–4 levels with their original appearance.

## Enemies and adventure objects

The object palette includes hedgehogs, frogs, bees, mushrooms, moving logs,
sinking stones, leaf lifts, flower bridges, ducklings, keys, gates, secrets,
checkpoints, signs, water and static stones. All are local Rust objects; no source
or runtime dependency on the website checkout is needed.

- **E** barks during play. Nearby hedgehogs sleep for 3–4 seconds, frogs for 2.2
  seconds, and bees for 1.6 seconds. Frogs crouch before hopping; bees bob in flight.
  Releasing and pressing E again produces another bark after a short cooldown.
- Mushrooms launch Nelinka. Logs move back and forth; leaves carry her up and down.
  Sinking stones warn for 0.9 seconds, descend for 1.8, pause for 1.5, then rise
  for 1.2 seconds. Their sinking state resets on a fall.
- Bark near a flower bell to open its three-petal bridge. Petals become solid
  after 0.6 seconds. The inspector controls petal width and step spacing.
- Touch ducklings, keys and secrets to collect them. A key opens gates on contact. Closed gates have a braced wooden door and
  a brass padlock; the door folds aside when unlocked.
  Grounded contact with a checkpoint sets the recovery position. Enemy contact
  and water return Nelinka there, preserving pickups, open gates and bridges.
  **R** restarts the entire snapshot, clearing progress.
- Select a sign and choose **Edit sign text**; Enter commits and Esc cancels.
  Object moves, placement, duplication, deletion and edits support Undo/Redo.

Object positions use the top-center of platforms/gates/water, the feet of
enemies/checkpoints/signs, and the center of pickups/flower bells. Patrol ranges
and travel paths appear when selected. The new object atlas uses painted bark, moss, leaf veins and warm textured animal
artwork, with mesh animation for bee wings, leaves and pennants. The
hedgehog and duckling use registered painted animation sheets; the original source
files and puppy art are retained unchanged.
`assets/MEADOW-OBJECTS-V2-PROVENANCE.txt` records the new atlas prompt and references.

Water uses WGSL fragment shaders: moving surface waves, distorted scene
reflections, refraction, drifting highlights, underwater light patterns and a soft
shoreline. Platform wakes and water-entry splashes create expanding ripples.
Barks emit soft expanding arcs; pickups, checkpoints and flowers release small
motes; sinking stones shed grains and pulse before descending. All effects are
cosmetic and leave authored geometry, collision and saves untouched. The shader
uses the scene framebuffer, updates its viewport sampling after resizing, and
starts a new ordered pass before drawing the character and interface.

## Build for the web

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
bash scripts/build-web.sh
python3 -m http.server 8080 --directory dist
```

Open `http://localhost:8080`. The same Rust editor and simulation run in WebAssembly.
The generated wasm-bindgen loader and all paths are relative, so the output can later be served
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
camera/interpolation reset after respawn, sound-event transitions, independent tab
history, file conflicts, folder renames, and recoverable deletion.

The native X11 interaction check uses only an isolated temporary workspace:
`python3 tools/native-tests/workspace.py` (requires xdotool, ImageMagick and Pillow).

For browser interaction checks, serve `dist/` on port 8765 in another terminal:

```sh
python3 -m http.server 8765 --bind 127.0.0.1 --directory dist
# In a second terminal:
npm ci --prefix tools/web-tests
cd tools/web-tests
npx playwright install chromium
npm test
```

Set `NELINKA_URL` to test another address. These checks use a real wgpu canvas (WebGL2 fallback); `npm run test:wgpu --prefix tools/web-tests` explicitly exercises WebGPU at 2× pixel density
and mouse/keyboard input, then inspect the saved level. They exercise shape
creation, undo/redo, body/endpoint/thickness dragging, playtest isolation, persistence and invalid
loads, object placement, sign editing, version-2 migration, tour loading, and stopping play before/after completing a level. The palette checks exercise search focus,
drag-and-drop placement/cancellation, numeric drag transactions, independent
scrolling, inspector visibility and window resizing. Screenshots are written
to the ignored `screenshots/` directory.
The branch check covers angled drawing, endpoint connections in either drag
direction, preview isolation, undo/redo, and a rendered forked-tree fixture.
The tree check covers trunk drawing, attachment to both trunk sides, tree palette
placement, preview cancellation, single-step undo/redo, and save/reload.
Headless branch tests also verify jumping through and landing on the authored edge,
tree ID allocation, document round trips, and isolated playtest snapshots.

For a visual review of the painted meadow and walking in both directions:

```sh
node tools/web-tests/art-review.cjs
node tools/web-tests/terrain-review.cjs
node tools/web-tests/gate-review.cjs
node tools/web-tests/creature-slopes.cjs
node tools/web-tests/fall-review.cjs
node tools/web-tests/effects.cjs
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
| `objects.rs` | Authored objects, shared geometry and headless enemy/platform state |
| `object_render.rs` | Painted object atlas, mesh animation and debug bounds |
| `water.rs` / `effects.rs` | Water shader, ripples and bounded cosmetic particles |
| `app.rs` | Editor input and playtest lifecycle |
| `app/ui.rs` | Egui toolbar, searchable visual palette, drag-and-drop and inspector |
| `render.rs`, `platform/` | Cached scene commands, instanced wgpu drawing, window/input and audio |
| `scenery.rs` | Painted panorama, atlas regions and surface vegetation |
| `animation.rs` | GPU-independent walk registration and stride sampling |
| `camera.rs` | Play camera follow and teleport handling without a graphics context |
| `presentation.rs` | Shared interpolated pose for the camera and character rendering |
| `workspace.rs` / `app/workspace_ui.rs` | Native tabs, independent editor sessions, folder tree and file operations |
| `sound_cues.rs` / `sound.rs` | Headless gameplay cue detection and native/WebAudio playback |
| `storage.rs` | Legacy native save loading and bounded browser storage bridge |

Near-term extensions: external tilesets and terrain brushes, reusable object
prefabs, rectangle selection and multi-object transforms, mesh caching for larger
levels and authored deformation.

The native editor has a folder explorer and multiple level tabs. Open a level with
one click; its undo history, selection, zoom and camera stay with its tab. The
explorer starts in `levels/`; **Level → Open folder** changes the folder without
closing existing tabs. Switch between **Explorer** and **Objects** at the top of
the left sidebar; each tab uses its full height and retains its scroll position.
The Objects tab also keeps its search and category filter when switching.

**Ctrl+N** creates a level, **Ctrl+S** saves its file, **Ctrl+Shift+S** saves a new
copy, **Ctrl+W** closes a tab, and **Ctrl+PageUp/PageDown** switches tabs. An asterisk
marks unsaved changes. Closing a dirty tab or quitting offers Save, Discard, and
Cancel. Right-click files/folders to rename, duplicate levels, or create subfolders;
removed levels go to `.trash` inside the workspace. Save As never overwrites an
existing name, and Save reports external file changes instead of replacing them.
The campaign manifest stays separate from editing level files. Folder management
is native-only; the browser workshop retains its import/export workflow.

Campaign and playtest audio share the credited bark, recorded material-specific
footsteps/landings (grass, soil, wood and stone), and recorded water splashes.
Five footstep variants per material and three splashes avoid immediate repeats;
footsteps follow the shared distance-based walk cycle, with at most two overlapping
footfalls and stronger landing volume. Supporting collision geometry selects the
material, including moving logs, stones and leaf platforms. Water impacts are
identified by the actual respawn cause, including side entry; an enemy near a
stream does not produce a splash. The level format and save data are unchanged.
Jump, pickup/rescue, checkpoint, spring, bridge/gate, enemy-calming, respawn and
completion effects remain procedural. Toggle **Sound**
in the workshop toolbar; the native campaign also supports **M**. The browser
campaign remembers its sound preference. Sound starts after a browser interaction,
never changes gameplay, and stays silent in edit mode. No music is included.

The original character art remains in `assets/` with `PROVENANCE.txt` intact.
The meadow art pass and revised walk sheet were generated for this project;
inputs and complete prompts are retained in `assets/MEADOW-PROVENANCE.txt` and
`assets/WALK-V3-PROVENANCE.txt`. Noto Sans and the vendored loader retain
their upstream licenses. See `assets/CREDITS.md`.

Water and waterfalls can be drawn by dragging a rectangle (click for a default size).
Select an object and drag its white square handles to resize it. The gold travel
endpoint sets a leaf lift's destination or a moving log's amplitude; press **N** to
toggle snapping. Waterfalls are animated scenery; place water beneath them for a
pool with the usual respawn behavior. Stone warning shakes, duckling waddles, water
motion and bark effects are cosmetic and do not alter authored collision geometry.

Frogs, hedgehogs and ducklings placed near terrain follow its top edge and tilt
around their feet on sloping grass and wood. Frogs land on the slope after hopping;
ground patrols cross joined slopes and turn at ledges or tall solid banks. Buried
placements rise to the exposed top of overlapping solid terrain; separate overhead
platforms and one-way trunks leave the lower floor usable. Editor previews use the same
footing, without changing authored anchors or patrol ranges. Bees keep flying.
Hedgehog footfalls follow actual travel along the slope and pause while sleeping. The
painted six-pose gait preserves phase through turns, with two curled sleeping
poses. Ducklings waddle within ten world units of their rescue anchor, pause and
blink, then turn back. Frame registration uses a fixed scale and foot baseline,
and the cosmetic waddle does not move the authored rescue target.

Sleeping frogs and bees close their eyes until they wake, following the creature’s
facing and slope. Hedgehogs retain their curled-up, closed-eye sleeping poses.

## Command buffers and GPU profiling

`cargo run --release` starts the complete wgpu editor. `--play` starts an editor
playtest and `--campaign` starts the campaign. The port covers terrain, branch
decoration, all objects, animated sprites, water, effects, UI, audio, and browser
storage/input; it does not change persisted level semantics or artwork provenance.

The high-level drawing API records ordered commands. Adjacent compatible commands
use instancing; transparent draws retain painter's order. Terrain and branch
commands rebuild when the authored snapshot changes. Uniform-color triangles
(including textured cave relief) share one unit mesh, with positions and UVs
in per-instance attributes. Camera motion therefore does not fill the geometry
cache with copies of those triangles or trigger bulk eviction stalls. GPU geometry is cached;
quads, ellipses and deforming sprites share meshes. Instance transforms, foliage
sway, puppy landing bend and object deformation execute in WGSL. Stream buffers,
native staging uploads, water uniforms and scene snapshots are reused. Water copies the
already-rendered scene at its authored position in the command stream, preserving
overlapping pool and waterfall behavior. UI thumbnails stay on the GPU. Browser
uploads use the browser-managed queue; the native backend recycles mapped staging
buffers.

For measurements in VS Code, select **Nelinka: Performance (Release, VSync)**
or **Nelinka: Performance (Release, Uncapped)** and use **Run Without Debugging**
(Ctrl+F5). The existing Editor/Play configurations are explicitly labeled Debug;
they compile the application and dependencies without optimization. The frame
panel and CSV identify build mode and requested presentation mode. VSync targets
the display cadence; uncapped mode requests no VSync but the compositor may still
limit presentation.

For repeatable captures without keyboard input, use
`cargo run --release -- --play --uncapped --frames 1200 --frame-csv /tmp/nelinka-frames.csv`.
The CSV records the final 300 frames, excluding startup from a sufficiently long
run. It uses the ordinary startup level (`level.json`); use a disposable working
directory containing a copy when benchmarking an authored level. Keep resolution,
camera, scene and other GPU workloads consistent between comparisons.

Press **F10** in the editor or campaign to toggle frame diagnostics: a rolling
300-frame graph, average FPS, mean/p95 frame interval, previous-frame host CPU
cost, scene commands/draws, water passes, cached meshes and instance upload size.
The panel identifies the actual GPU backend and adapter and reports light-texture
updates and shadow texels; these counters are included in the CSV.
Frame intervals include presentation pacing; host CPU time includes egui and
render submission, not GPU execution. Draw/upload counts exclude UI and thumbnails; the mesh cache is shared.
Use **Copy frame CSV** to export the rolling samples (also available in browsers).

On native builds, **F9** or **Save screenshot + CSV** writes a PNG and companion
CSV under `captures/` without ending the game. The CSV contains the recent frames
at the request; the screenshot arrives asynchronously from the following paint.
For an actual GPU timeline, run `scripts/capture-frame.sh --play` (or
`--campaign`). This builds release and records 600 frames with Nsight Systems;
set `CAPTURE_FRAMES` for a longer capture or `NSYS` for its executable path.
Pass `--uncapped` for throughput experiments. The resulting `.nsys-rep` contains
Vulkan calls and scene/water/UI GPU markers; it is not a RenderDoc replay capture.

Native captures and bounded runs:

```sh
cargo build --release
# Capture the complete editor, including its UI:
target/release/nelinka --screenshot /tmp/nelinka-editor.png
# Capture Vulkan API calls and named GPU passes on NVIDIA:
WGPU_DEBUG=1 nsys profile --trace=vulkan,vulkan-annotations --sample=none --cpuctxsw=none -o /tmp/nelinka-full \
  target/release/nelinka --play --frames 600
# Opt out of vsync for a separate throughput experiment:
target/release/nelinka --play --frames 600 --uncapped
```

Keep the window visible during captures. Compare the same level, camera, resolution
and presentation settings; frame rates from the early preview are not a baseline
for the complete game. Nsight overhead and compositor pacing affect measurements.
No performance percentage is claimed without a matched baseline.

The optional `nelinka-wgpu` binary remains a small deterministic GPU regression
harness for the original instanced terrain/sprite path, not the application entry
point. It supports offscreen captures, JSON input replays and layer/buffer-growth
checks. It intentionally excludes objects, editor UI and audio:

```sh
cargo build --release --no-default-features --features wgpu-preview --bin nelinka-wgpu
python3 tools/native-tests/wgpu.py
target/release/nelinka-wgpu --play --headless /tmp/nelinka-replay.png --frames 120
```

## Campaign and website releases

Build with `bash scripts/build-web.sh`, serve `dist/`, then open `player.html`
for the campaign or `index.html` for the workshop. The six Czech adventures
are documented in [levels/README.md](levels/README.md). All chapters are
selectable; unfinished runs resume their checkpoints and rescued companions.
Completed chapters replay from the start, preserving completion badges and
best treat counts. Restart clears only the current run. Native campaign saves
use `campaign-progress-v4.json`; browser campaign saves use `nelinka-campaign-v4`.
The previous campaign saves remain intact. Version-3 progress preserves all five
existing chapters and adds a fresh sixth chapter, **Pod zemí**. Older saves retain
their existing migration rules.
The authored editor document and undo history are never used by the campaign.

After committing a release, run `python3 scripts/package-web.py`. It rebuilds
WASM from the clean committed tree and writes `dist/release/`: the player is
`index.html`, the editor is `workshop.html`, and `release.json` records the source
commit and SHA-256 of every packaged file, including retained art provenance.
Copy that directory into a versioned website release and pin it there. The
website needs no Rust compiler, sibling checkout or machine-specific symlink.
Packaging never deploys; publication is a separate, explicitly requested step.

With `dist/` served on port 8765, `node tools/web-tests/campaign.cjs` checks
selection, keyboard/touch input, pause, persistence, completion and advancement.
Set `NELINKA_CAMPAIGN_URL` to test a packaged or deployed player.
