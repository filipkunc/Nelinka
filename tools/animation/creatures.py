"""Export the visible rigid cutouts and their evaluated joints in sprite pixels."""
import json
import bpy
from mathutils import Vector

scene = bpy.context.scene
rig, = [obj for obj in scene.objects if obj.type == "ARMATURE"]


def pixel(point):
    if abs(point.z) > 0.0001:
        raise ValueError("Bone left the sprite plane")
    return [round(192 + 100 * point.x, 4), round(344 - 100 * point.y, 4)]


def layer(obj, bones):
    name = obj.constraints[0].subtarget
    bone = bones[name]
    if abs(bone.length - bone.bone.length) > 0.0001:
        raise ValueError(f"{name} stretched")
    transform = bone.matrix @ bone.bone.matrix_local.inverted()
    x, row, w, h = obj["crop"]
    y = 240 if name != "Body" else 0
    origin = Vector(((x - 192) / 100, (344 - y) / 100, 0))
    return dict(crop=[x, row, w, h], origin=pixel(transform @ origin),
                axis=[round(transform[0][0], 6), round(-transform[1][0], 6)],
                joints=[pixel(bone.head), pixel(bone.tail)], far=name.endswith(".Far"))


def sample(frame):
    scene.frame_set(frame)
    bones = rig.evaluated_get(bpy.context.evaluated_depsgraph_get()).pose.bones
    layers = sorted((obj for obj in scene.objects if obj.type == "EMPTY" and not obj.hide_viewport),
                    key=lambda obj: obj.location.z)
    return [layer(obj, bones) for obj in layers]


frames = [sample(f) for f in range(1, 9)]
print("NELINKA_CLIP=" + json.dumps(frames, separators=(",", ":")))
