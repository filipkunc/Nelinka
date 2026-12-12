# Nelinka — adventures and World Workshop

A new Rust game and integrated level editor. The first milestone is the authoring
loop: draw terrain, reshape it with three handles, press **Tab** to play, and return
to exactly the same document, camera, selection and undo history.

The original game's enemy and object types are available in the editor, with an
Objects tour level. The five original adventures are recreated as standalone
levels, with campaign progression, checkpoint saves, touch controls and the
original recorded bark in the browser. It lives independently of FilipKuncCom and IronJump. No runtime files are
loaded from either repository.

The campaign starts in Czech. Choose **English** in the menu or while paused,
and **Čeština** to switch back. The browser remembers this separately from
campaign progress. The native choice lasts for the session. Custom campaign
and level names stay as authored.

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

## Browser level library and custom campaigns

The workshop is a static site: levels never upload to a server. **New** creates a
blank level; **Save to library** names and stores the current authored level in
this browser. **My library → Edit** reopens it, and subsequent library saves update
that entry. New, imported and saved levels open in separate tabs. Each tab retains
its own edits, selection, camera and undo history while the page stays open.
Reopening a library level focuses its existing tab. Unsaved tabs show an asterisk,
and closing them asks before discarding edits. Save each tab before reloading.
**Save / Ctrl+S** updates the current library entry or campaign chapter as well as
the legacy browser save slot; **Load** still loads that legacy slot.

**My library → Customize built-in campaign** creates and saves a complete local
campaign copy containing all five adventures in their original order, then opens
its chapters in tabs. Edit any chapter and **Save / Ctrl+S** or **Save chapter**;
**My library → Play campaign** plays the full edited campaign and **Export campaign
JSON** shares it. **Open all chapters** reopens the current draft without replacing
it. Starting another customization asks before replacing an existing draft and
keeps existing tabs open. Library levels and the bundled game stay unchanged.

**Export JSON** downloads the current authored document, including unsaved edits,
even when browser storage is unavailable. **Import JSON** validates and migrates
levels before opening them; invalid files leave both the editor and stored saves
untouched. Share these files directly with other people, who can import them into
the same workshop. Level files are limited to 4 MB.

In **My library**, add saved levels to a campaign, name it, and use the up/down
buttons to arrange chapters. Chapters contain independent copies of their levels;
**Edit chapter** opens that chapter in a tab and **Save chapter** updates it.
Reordering chapters preserves their open tabs. **Export campaign JSON**
creates one self-contained file with all chapters. **Import JSON** also accepts
campaign files. The campaign format is `nelinka-campaign`, version 1, with a name
and 1–100 embedded level documents (16 MB total limit). Each embedded document uses
the existing level validation and migrations.

**Play campaign** opens the existing browser player with the custom chapters and
local checkpoint progress in a new browser tab, keeping all editor tabs open. The latest custom campaign's progress is stored
separately from the five built-in adventures, and restored only for an exact match
of the campaign contents. Changing the campaign starts fresh progress. The active
campaign is transferred through the player tab's session storage, not through a server
or public URL. The library keeps one campaign draft; export files to keep several.

Rust owns the library, campaign ordering, save destinations, validation and tab
histories in headless modules. The workshop DOM and browser file APIs live in
strict TypeScript (`web/src/storage.ts`); its generated JavaScript is a build
artifact. Run `npm ci --prefix web` once before the web build. No build or runtime
dependency on another checkout is introduced.

Library saves are explicit, not automatic. Local data belongs to this browser and
website origin; it does not sync across devices and clearing site data removes it.
Export JSON for lasting backups. Storage failures are reported and still allow
exporting the work in memory. No database, account, upload endpoint or deployment
is introduced. The release packager preserves the workshop/player navigation for
the website's `workshop.html` and `index.html` entry points.

Run `node tools/web-tests/library.cjs` against a locally served web build to check
imports, exports, library persistence, campaign playback and storage failures.
`node tools/web-tests/tabs-zoom.cjs` checks built-in chapter tabs, independent undo,
direct chapter saves, and gradual pixel/line/page wheel zoom.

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

Choose **Tileset** beside **Level** in the top toolbar to switch the open level
between **Meadow**, **Autumn night** and **Winter snow**. The terrain palette
shows the current artwork. Drag a shape from the palette to place it, or select
existing terrain and choose **Inspector → Material** to change its material.
The tileset applies to the whole level, including its scenery, weather and
Nelinka's outfit. A tileset change supports undo and saves with the level.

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

Build an opening from **Cave rock edge**, **Hanging vines**, **Loose rock** and
**Grass tuft** in the terrain palette. Each is a separate decorative object:
click or drag to place it, use its handles to resize, and use **Flip horizontally**
in the inspector to face the other direction. Combine them with a **Cave backdrop**
and ordinary sloping floors and roofs; scenery adds no collision or extra terrain.
Backdrops no longer generate decorations automatically. Older levels migrate their
existing cave details into selectable objects when opened.

Hanging vines arrange individual brush-textured leaves from the original painted
art along procedural stems with soft translucent edges. Increasing
height adds leaves; increasing width adds strands. Each object's pattern stays
stable when moved, flipped or reloaded, and vines remain non-colliding scenery.

Cave rear walls have irregular rock strata, and the example's hanging formations
use real solid sloped terrain. Choose **Mine lamp** in the palette and click its
ceiling attachment point to hang a caged lantern. Its warm glow is steady;
lamps do not block movement. Their light warms the dog and nearby objects.
Soft shadows come from coarse silhouettes projected directly away from each lamp:
a stable six-point outline for Nelinka, simple outlines for props and creatures,
and the shared authored geometry for terrain and platforms. Fine fur and leg
animation stays in the painted artwork. Small floating collectibles do not cast
shadows, keeping the cave readable.

Each lamp draws opaque shadow polygons into a **512 × 512 mask**, so overlapping
shadows form a union. A fixed nine-sample tent blur softens and downsamples it into
a **256 × 256 light texture** with a warm radial gradient. Supersampling makes
small movements steadier. Shadows reduce only their own lamp's light;
another lamp can fill them. This replaces the angular ray maps, depth packing,
PCF filters and per-caster intersection caches. The renderer uses ordinary
instanced triangles and two small rendering passes per updated lamp.

One cache per visible lamp reuses the result until its position or nearby caster
geometry changes. Pan, zoom and display density do not change the mask resolution.
Unused lamp textures are released. The fixed softness is an artistic approximation,
and a lamp inside a caster ignores that caster to avoid unstable projections.
Lighting is cosmetic: collision, authored documents and undo history are unchanged.

`cargo test --no-default-features --test lighting` checks projection direction,
render-pose alignment, shared terrain geometry and near-light edge cases.
With a release web build served locally, `node tools/web-tests/lighting.cjs`
checks actual rendered shadows, motion stability, overlapping casters, two lamps,
and cache reuse. Pass `--webgpu` for WebGPU or `NELINKA_DPR=2` for high pixel density.
`node tools/web-tests/lighting-cost.cjs` measures whole-frame browser cadence;
its software-renderer results are not hardware GPU timings or an FPS guarantee.

Version 8 makes cave edges, vines, rocks and tufts independently editable.
Versions 2–7 migrate existing cave-mouth decorations into objects while preserving
authored terrain and existing object IDs.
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
- Hold **Shift** while moving to walk at a quarter of normal speed. Release
  Shift to run with the classic paired hind-leg push. The game builds eight
  walking poses, 24 running poses and two airborne poses once at startup
  from [Blender joint samples](art/nelinka/README.md) and shared painted parts.
  Only re-exporting the poses requires Blender.
  Seasonal coats follow the shoulders. The animation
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
hedgehog and duckling use Blender bones to move painted cutouts. The original
source files and puppy art are retained unchanged.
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

In VS Code, select **Nelinka: WebGPU (Release, Chrome)** and press **F5**.
The launch task builds release WASM, waits for a local server on port 8080, then
opens Chrome with WebGPU enabled. The build needs `wasm-bindgen` 0.2.129 on VS
Code's `PATH`, or `WASM_BINDGEN` set to that executable. The server remains
available between launches; stop it with **Tasks: Terminate Task → Nelinka:
Serve web**. Press **F10** in the game to check the actual backend and adapter.
The Linux arguments follow the [WebGPU implementation guidance](https://github.com/gpuweb/gpuweb/wiki/Implementation-Status).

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
completion effects remain procedural. Nearby bees buzz with fluttering wings,
hedgehogs make breathy snuffles and rustle through grass as they move, and frogs
give louder two-part croaks at takeoff, with several seconds between calls. These original synthesized voices each have three variants,
varied call spacing, distance attenuation, and a shared per-species voice limit.
Sleeping creatures do not start calls. Waterfalls have a continuous rushing-water
loop with smooth distance fades measured from the whole water sheet; multiple falls
share one loop so their volume stays bounded. Wildlife and water use the same mute
and playtest lifecycle as other sounds; no additional assets or dependencies are required. Toggle **Sound**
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

Waterfalls use continuous, staggered translucent brush strokes, soft foam and fine
spray. Integer-seeded flow noise keeps brush marks seamless across graphics backends.
In play, the ribbons part around Nelinka's back, small rivulets cross her coat,
and droplets carry her movement briefly out of the stream. Moving refraction bends
the scenery and the dog inside the sheet. The dog pass copies only a padded patch
around her displayed sprite, without adding another water tint. These effects follow
the interpolated pose, clear on restart/respawn, and leave the pool shader and
authored level unchanged. `npm run test:waterfall` in `tools/web-tests` exercises
the interaction in WebGL2 and WebGPU; review frames go to `screenshots/waterfall/`.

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
cache with copies of those triangles or trigger bulk eviction stalls. Quads,
ellipses and deforming sprites also share meshes. Other meshes use reusable
vertex/index streams; adjacent meshes with the same texture and instance
parameters draw together. Glyphs share append-only atlas pages with replicated
edge gutters, keeping linear filtering and existing artwork intact. Instance
transforms, foliage sway, puppy landing bend and object deformation execute in
WGSL.

Light masks/resolves, palette thumbnails and the scene queue into one game
submission per frame, before egui's own submission. Viewports and ripple
parameters occupy separate device-aligned ranges in one uniform buffer; all
instances use distinct ranges in a frame-wide stream. Each nonempty stream is
uploaded once. Browser uploads use `Queue::write_buffer`; native uploads reuse a
`StagingBelt`. Pipeline, texture and geometry bindings change only as needed
within each pass. Views, samplers, bind groups and buffer capacities are reused.
Queued targets are retired only after submission, including old-size water
snapshots. Water still copies the already-rendered scene at each authored
position, preserving overlapping pools and waterfalls. UI thumbnails stay on the
GPU.

`tools/web-tests/command-audit.cjs` records WebGPU submissions, writes, draws,
bindings (including buffer ranges) and batch breaks in the fixed moving burrow
scene. `NELINKA_URL` selects the build; `NELINKA_AUDIT_OUTPUT` selects the JSON
output. `tools/web-tests/render-batching.cjs` checks actual uniform ranges,
thumbnail lifetimes, multiple lights and ordered water snapshots. Supply
`NELINKA_BASELINE_URL` for frozen-time before/after pixel comparison; `--webgl`
and `NELINKA_DPR=2` exercise fallback and physical resolution. The optional
native readback regression is:

```sh
cargo test --bin nelinka native_staging -- --ignored --nocapture
```

For matched whole-frame software-renderer cadence, use
`tools/web-tests/lighting-cost.cjs` with `NELINKA_BASELINE_URL`, `NELINKA_URL`,
`NELINKA_REPEATS=2` and optionally `--webgpu`. `NELINKA_RAW_SAMPLES=1` includes
samples for pooled mean/p95 analysis. Output records the adapter, browser and
physical canvas size. These timings include pacing and browser work; they are
not GPU execution time or evidence of a hardware speedup.

The 2026-10-25 burrow audit measured the following complete-frame calls at a
1440×944 browser viewport, DPR 1 (egui excluded):

| Work | Baseline | Upload/state changes | With glyph/mesh batching |
| --- | ---: | ---: | ---: |
| Game queue submissions, 2 / 3 updated lights | 5 / 7 | 1 / 1 | 1 / 1 |
| Buffer writes, 2 / 3 updated lights | 12 / 16 | 2 / 2 | 4 / 4 |
| Scene draws | 192 | 192 | 82 |
| Scene pipeline bindings | 192 | 4 | 4 |
| Scene texture bindings | 192 | 137 | 48 |
| Scene geometry vertex bindings | 192 | 87 | 66 |

Final scene index bindings also fell from 192 to 66. Redundant pipeline,
texture, vertex and index bindings are zero. Lighting still adds two draws per
updated light; total passes remain 8 / 10. The final frame has no geometry buffer
or texture-view creation, versus 6 buffers and 5 / 7 views in the baseline.
The geometry streams add roughly 11 KiB of uploads per frame, and uniform
alignment adds padding: measured buffer-write volume is about 119 / 122 KiB,
versus 106 / 110 KiB. These write totals exclude mapped geometry initialization,
texture uploads and egui.

Texture-only scene breaks fell from 105 to 16; geometry-only breaks fell from 55
to 34. The 28 breaks changing both remain: different authored texture sheets,
shared triangles/quads/ellipses and deformation grids still require compatible
bindings while retaining transparent order. Shadow mask resolution, nine-tap
light resolve, water copies and shaded pixel work are unchanged. Fewer API calls
are not a hardware frame-rate claim. The measured environment, timing samples,
visual comparisons and validation results are recorded in
[the optimization results](tools/web-tests/performance-results-20261025.json).

Matched SwiftShader cadence (Chromium 148.0.7778.96, physical canvas 1440×900,
DPR 1; two runs of 120 samples, 30 warm-up frames, reversed build order on the
second run; values below pool 240 samples per build/scene):

| Software backend / scene | Before mean / p95 (ms) | After mean / p95 (ms) |
| --- | ---: | ---: |
| WebGPU, unlit | 34.44 / 50.00 | 34.37 / 50.00 |
| WebGPU, static lights | 47.84 / 50.10 | 47.50 / 50.10 |
| WebGPU, moving | 50.76 / 66.60 | 51.39 / 66.70 |
| WebGL, unlit | 40.48 / 50.10 | 40.35 / 50.10 |
| WebGL, static lights | 52.98 / 66.70 | 53.12 / 66.70 |
| WebGL, moving | 53.89 / 83.30 | 56.11 / 66.70 |

The moving-scene means did not improve in these software-rendered runs. Hardware
measurements remain necessary; no GPU duration was inferred by subtracting host
CPU time. Frozen-time burrow and two-light water images are identical at DPR 1
on both backends. At DPR 2, only one or two color-channel values differ by one
out of 255. Existing shadow tests keep their original thresholds (largest motion
step 4.67 at DPR 1, 4.63 at DPR 2; limit 8). Formatting, clippy with warnings
denied, 105 core tests, 112 all-feature tests, the explicit native staging
readback test, release web build, editor smoke, water, underground, palette,
painter-order and all four lighting backend/density combinations passed.

For WebGPU spike diagnosis, the optional probes below use isolated Playwright
browser contexts. Install the browser-test dependencies with
`npm ci --prefix tools/web-tests` and, if needed, install Chromium with
`npx --prefix tools/web-tests playwright install chromium`. Build the release
site with `scripts/build-web.sh`, then serve it in a separate terminal:

```sh
python3 -m http.server 8795 --bind 127.0.0.1 --directory dist
```

Run these commands from the repository root. `NELINKA_URL` selects another local
build. The first probe correlates submission gaps with light updates, GPU
allocations and callback duration; its API wrappers add overhead. Verify the
recorded adapter and physical canvas size: headless Chromium can choose
SwiftShader even when `NELINKA_HARDWARE=1` requests the default adapter.

```sh
NELINKA_HARDWARE=1 NELINKA_HEADED=1 NELINKA_SAMPLES=1800 \
  node tools/web-tests/lighting-spikes.cjs

NELINKA_MODE=moving NELINKA_TRACE=/tmp/nelinka.pftrace \
  node tools/web-tests/webgpu-trace.cjs
```

The trace recorder opens a visible Chromium window and records Perfetto data
without per-frame JavaScript wrappers or Playwright polling. It saves browser
revision, adapter, canvas, launch flags and GPU details alongside the trace.
`NELINKA_SECONDS` sets the duration (default 12, maximum 60). Trace modes are
`static` (editor with cached lights), `idle` (stationary play), `moving`, `unlit`
(moving with lamps removed), and `minimal` (one WebGPU clear pass, fixed
2088×1305 backing size). The spike probe instead supports `static`, `moving`,
`unlit` and `traverse`; `NELINKA_OUTPUT` selects its JSON output path.

Open `.pftrace` files in [Perfetto](https://ui.perfetto.dev), or use its
[trace processor](https://perfetto.dev/docs/quickstart/trace-analysis):

```sh
trace_processor query -f tools/web-tests/webgpu-trace.sql /tmp/nelinka.pftrace

NELINKA_MODE=minimal NELINKA_BROWSER_ARGS='["--enable-gpu-service-tracing"]' \
  NELINKA_TRACE=/tmp/nelinka-gl.pftrace node tools/web-tests/webgpu-trace.cjs
trace_processor query -f tools/web-tests/webgpu-gl-calls.sql /tmp/nelinka-gl.pftrace
```

These queries measure host callback intervals and GPU-process task durations,
not isolated GPU execution times. Keep other profiling/build tasks idle while
recording; check the saved buffer-loss flag and SQL trace-health output. Keep raw
captures and downloaded upstream sources under the gitignored `captures/` or
outside the checkout.

On 2026-10-26, Chromium 148.0.7778.96 with an RTX 5070 Ti and NVIDIA 615.78.08
showed 43–49 ms `glDeleteSemaphoresEXT` calls exactly every 512 deletions in the
full-game trace, also reproduced by the minimal canvas. This strongly matches
the [NVIDIA semaphore-cleanup report and reproduction confirmation (6931032)](https://forums.developer.nvidia.com/t/615-71-09-gldeletesemaphoresext-blocks-for-16-ms-on-every-512th-call-gl-ext-semaphore-fd/385870).
Setting `NELINKA_BROWSER_ARGS='["--use-angle=vulkan"]'` avoided the periodic
stall in the local comparison. This is an isolated browser-launch workaround,
not a game change or a guarantee for other drivers; websites cannot set it for
visitors. GC pauses did not overlap the periodic stalls in those captures.

For measurements in VS Code, select **Nelinka: Performance (Release, VSync)**
or **Nelinka: Performance (Release, Uncapped)** and use **Run Without Debugging**
(Ctrl+F5). The existing Editor/Play configurations are explicitly labeled Debug;
they compile the application without optimization. The tiny-skia rasterizer
uses optimization in both modes to speed up sprite assembly. The frame
panel and CSV identify build mode and requested presentation mode. VSync targets
the display cadence; uncapped mode requests no VSync but the compositor may still
limit presentation.

For repeatable captures without keyboard input, use
`cargo run --release -- --play --uncapped --frames 1200 --frame-csv /tmp/nelinka-frames.csv`.
The CSV records the final 300 frames, excluding startup from a sufficiently long
run. It uses the ordinary startup level (`level.json`); use a disposable working
directory containing a copy when benchmarking an authored level. Keep resolution,
camera, scene and other GPU workloads consistent between comparisons.

Press **F8** to show bones in the editor, playtest or campaign. The same
switch appears in the F10 panel and the campaign pause menu. Cyan shows
the body and visible limbs, amber shows the far legs. Closing the frame
panel leaves the bones visible until you toggle them off.

Press **F10** in the editor or campaign, or toggle **Výkon (F10)** in the
campaign pause menu on any platform (including mobile), to show frame diagnostics: a rolling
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
for the campaign or `index.html` for the workshop. Both pages show byte-based
loading progress and keep a preparation indicator visible until the first frame.
The build includes a deterministic `nelinka_bg.wasm.gz`; browsers with streaming
gzip decompression download this smaller artifact and compile while it arrives.
Older browsers fall back to the raw WASM. Keep both files in hosted releases;
no server compression configuration is required. Loading failures offer a retry.
The campaign's portrait layout fits touch controls down to 360 CSS pixels, with
44-pixel minimum targets and a single compact HUD row with icon sound/pause
buttons. The pause menu provides the same performance-overlay toggle as F10.
`node tools/web-tests/loading.cjs` checks loading/retry and portrait multi-touch.

The five Czech adventures
are documented in [levels/README.md](levels/README.md). All chapters are
selectable; unfinished runs resume their checkpoints and rescued companions.
Completed chapters replay from the start, preserving completion badges and
best treat counts. Restart clears only the current run. Native campaign saves
use `campaign-progress-v5.json`; browser campaign saves use `nelinka-campaign-v5`.
The previous campaign saves remain intact. Version-4 progress preserves the first five chapters and redirects a saved
burrow run to the finale. The burrow remains available in the workshop. Older
saves retain their existing migration rules.
The authored editor document and undo history are never used by the campaign.

After committing a release, run `python3 scripts/package-web.py`. It rebuilds
WASM from the clean committed tree and writes `dist/release/`: the player is
`index.html`, the editor is `workshop.html`, and `release.json` records the source
commit and SHA-256 of every packaged file, including retained art provenance.
Copy that directory into a versioned website release and pin it there. The
website needs no Rust compiler, sibling checkout or machine-specific symlink.
Packaging never deploys; publication is a separate, explicitly requested step.

On pushes to `main`, Check and build runs native Rust checks alongside the web
build. It retains one web archive in the commit's draft GitHub release. Seven
browser jobs verify that archive's SHA-256 and exercise it in parallel. If a
browser job fails, choose **Re-run failed jobs** in GitHub Actions to retry that
group against the same archive. The release notes record the validated digest
after the Rust and browser jobs pass.

With `dist/` served on port 8765, `node tools/web-tests/campaign.cjs` checks
selection, keyboard/touch input, pause, persistence, completion and advancement.
Set `NELINKA_CAMPAIGN_URL` to test a packaged or deployed player.
