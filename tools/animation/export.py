"""Read the evaluated Blender pose, including IK, for the Rust sprite baker."""
import json
import math
import sys
from pathlib import Path

import bpy

scene = bpy.context.scene
rig = scene.objects["Nelinka"]
limbs = ("Hind.Near", "Fore.Near", "Hind.Far", "Fore.Far")
overlay = []


def screen(point):
    if abs(point.z) > 0.0001:
        raise ValueError("A control has left the side-view plane")
    return [round(228 + point.x * 100, 4), round(224 - point.y * 100, 4)]


def angle(bone):
    vector = bone.vector
    return math.degrees(math.atan2(-vector.y, vector.x))


def sample(frame):
    scene.frame_set(frame)
    bones = rig.evaluated_get(bpy.context.evaluated_depsgraph_get()).pose.bones
    for bone in bones:
        if abs(bone.length - bone.bone.length) > 0.0001:
            raise ValueError(f"{bone.name} stretched at frame {frame}")
    body = bones["Body"]
    x, y = screen(body.head)
    pitch = math.remainder(angle(body) - math.degrees(math.atan2(9, -117)), 360)
    ear = math.remainder(angle(bones["Ear"]) - math.degrees(math.atan2(56, -13)) - pitch, 360)
    legs = []
    chains = []
    controls = []
    for name in limbs:
        upper, lower, wrist, toe = (bones[f"{part}.{name}"] for part in ("Upper", "Lower", "Wrist", "Toe"))
        bend = upper.vector.cross(lower.vector).z
        if bend * (-1 if name.startswith("Hind") else 1) < -0.00001:
            raise ValueError(f"{name} knee or elbow flipped at frame {frame}")
        legs.append({
            "joints": [screen(v) for v in (upper.head, upper.tail, lower.tail, wrist.tail)],
            "toe": round(angle(toe), 4),
        })
        chains.append(legs[-1]["joints"] + [screen(toe.tail)])
        ik = bones[f"IK.{name}"]
        controls.append([screen(ik.head), screen(ik.tail)])
    overlay.append({
        "body": [screen(body.head), screen(body.tail)],
        "ear": [screen(bones["Ear"].head), screen(bones["Ear"].tail)],
        "legs": chains,
        "controls": controls,
    })
    return {
        "root": [round(x - 249, 4), round(y - 130, 4), round(pitch, 4)],
        "ear": round(ear, 4),
        "legs": legs,
    }


frames = [sample(f) for f in range(1, scene.frame_end + 1)]
if scene.frame_end > 2 and frames[0] != sample(scene.frame_end + 1):
    raise ValueError("Copy the opening pose to the frame after the end to close the loop")
if "--" in sys.argv:
    destination, = sys.argv[sys.argv.index("--") + 1:]
    Path(destination).write_text(json.dumps(overlay[:len(frames)], separators=(",", ":")) + "\n")
print("NELINKA_CLIP=" + json.dumps(frames, separators=(",", ":")))
