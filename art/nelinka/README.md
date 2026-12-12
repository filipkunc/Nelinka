# Editing the Blender animations

Open the relevant file in Blender 5.0.1. All seven rigs use the XY plane
and a top view (Numpad 7). Neli, the hedgehog and the duckling use 100
source pixels per Blender unit. The bee and frog use 100 world units per
Blender unit.

| File | Frames | Playback |
| --- | --- | --- |
| `Walk.blend` | 1–8, repeat 1 at 9 | Shift walk, 42 units per stride |
| `Bound.blend` | 1–24, repeat 1 at 25 | Run, 132 units per stride |
| `Air.blend` | 1, 2 | Rising below −30 vertical velocity, then falling |
| `../creatures/Duckling.blend` | 1–6, 7, 8 | Waddle, rest, blink |
| `../creatures/Hedgehog.blend` | 1–6, 7–8 | Walk, curled sleeping poses |
| `../creatures/Bee.blend` | 1–3, 4 | Flight center, down, up, sleep |
| `../creatures/Frog.blend` | 1–3, 4–6 | Rest, crouch, hop, sleep center, exhale, inhale |

## Bee and frog

In Pose Mode, scale **Body** along X or Y around the bottom center.
Move **Wings** or **Breath** in XY to bend the weighted mesh. Key the
change at the marked frame. Keep the rest bones, mesh weights, sprite
properties and visibility keys intact. Both files pack the meadow atlas
for preview. The game samples the same crops from the original atlas.

The frames are control poses. Rust blends from center toward either extreme
using the flight or breathing sine wave. Gameplay selects the frog phase
and sleep state. The exporter checks each evaluated vertex against the
shader deformation. Run `cargo run --locked --example walk_cycle` and
`cargo test --locked --test creature_animation` after editing. Commit the
Blender file and corresponding JSON in `src/animation/` together.

## Duckling and hedgehog

For the duckling and hedgehog, pose the body and feet independently.
The image empties follow the bones. Their visibility keys select the
alternate paintings for blinking and sleeping. Keep the crop properties,
rest pose and constraints intact. Rust applies the gameplay timing, slope,
direction, breathing and rescue offset to the exported poses.

## Neli's rig

Open [Bound.blend](Bound.blend) in Blender 5.0.1. The file contains the
armature, action and packed painted torso and ear. It opens in Pose Mode
with the leg chains hidden and their controls visible. In the armature
properties, enable the **Legs · two-bone IK** collection to inspect them.
The viewport shows simplified limb shapes. The Rust baker draws the fur,
outlines and toes from the evaluated joints.

The side view is Blender's top view (Numpad 7). The animation lies in XY.
One Blender unit is 100 atlas pixels. Keep the rig object and rest pose
unchanged. Select the named bones in Pose Mode to adjust the action.

- Move **Body** with G or pitch it with R. The head, harness and tail follow
  the torso. **Ear** rotates independently.
- Move **IK.Fore.Near**, **IK.Hind.Near** or the corresponding **Far**
  controls with G. Each controls the end of a two-bone chain. Rotate the
  control to angle the wrist or hock. Rotate **Toe** to point the paw.
  The controls stop affecting reach at full extension. Scaling is locked.
- Insert location and rotation keys after editing. The twelve key poses
  are on the odd frames from 1 to 23. Frame 5 corresponds to the old
  third drawing. Play frames 1–24 at 52 fps. Frame 25 repeats frame 1
  to close the loop. Copy changes to the first pose to frame 25 too.
- Save the file, then run these commands from the repository root with
  Blender on PATH.

```sh
cargo run --locked --example walk_cycle
cargo test --locked --test sprite_playback
```

The example launches Blender in the background. The Neli exporter checks
the side plane, bone lengths, bend directions and loop closure. Keep edited
Blender files with their generated JSON under `src/animation/` and the
`assets/*-parts.png` files. The painter also writes the offline ground
review sheet `assets/nelinka-walk-v4.png`, airborne preview
`target/air-review.png` and campaign thumbnail `assets/nelinka-menu.png`.
The game uses the JSON for the bones, coat and artwork. It uploads one
parts texture and a 7,952-byte uniform buffer. For the selected pose,
`assets/shaders/puppy.wgsl` rotates the painted body and ear and draws
tapered segments around the joints. The Blender preview triangles stay in
the authoring tool. The separate 8 × 4 grid bends on landing. Ducklings
and hedgehogs use rigid layers.

`bash scripts/build-lamp.sh` exports the same shader (including a WebGL 2
translation), palette and parts for the article. Its optional CPU fallback
uses the reference painter to draw one pose at a time.
Use **F8** to inspect the skeletons in the editor and game.

The game advances through the poses by distance. Its top speed of
285 units/s and stride of 132 units give a 0.463 s cycle. Normal builds
and players need neither Blender nor Python.

For a frame-by-frame overlay, pass a destination after `--` to export
the evaluated body, ear, four leg chains including toes, and four IK
controls in sprite coordinates. The optional second path exports the Blender
triangles in bone-local coordinates and checks rigidity across the clip.

```sh
blender -b art/nelinka/Bound.blend --python-exit-code 1 \
  -P tools/animation/export.py -- /tmp/bound-joints.json /tmp/bound-mesh.json
```

Check frames 19–22 for front support before the first hind paw reaches
the ground on frame 23. At frame 21 both front paws should be down.
