"""Bake the meadow atlas rigs into the game's sinusoidally weighted sprite grid."""
import json
import math

import bpy
from mathutils import Vector

scene = bpy.context.scene
rig, = [obj for obj in scene.objects if obj.type == "ARMATURE"]
control = {"Bee": "Wings", "Frog": "Breath"}[rig.name]


def pixel(point):
    if abs(point.z) > 1e-5:
        raise ValueError("Rig left the sprite plane")
    return [round(100 * point.x, 4), round(-100 * point.y, 4)]


def sample(frame):
    scene.frame_set(frame)
    graph = bpy.context.evaluated_depsgraph_get()
    bones = rig.evaluated_get(graph).pose.bones
    body = bones["Body"]
    width, height, _ = body.matrix.to_scale()
    bend = bones[control].head - Vector((0, height, 0))
    skin, = [obj for obj in scene.objects if obj.type == "MESH" and not obj.hide_viewport]
    posed = skin.evaluated_get(graph)
    # Reject edits the compact GPU representation cannot reproduce.
    for rest, vertex in zip(skin.data.vertices, posed.data.vertices, strict=True):
        x, y, _ = rest.co
        expected = Vector((x * width, y * height, 0)) + bend * (math.cos(math.pi * x) * y)
        if (posed.matrix_world @ vertex.co - expected).length > 1e-5:
            raise ValueError(f"Unsupported mesh deformation at frame {frame}")
    return dict(sprite=skin["sprite"], size=pixel(Vector((width, -height, 0))),
                bend=pixel(bend), joint=pixel(body.tail))


frames = [sample(f) for f in range(1, scene.frame_end + 1)]
print("NELINKA_CLIP=" + json.dumps(frames, separators=(",", ":")))
