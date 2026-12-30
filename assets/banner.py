"""Turns the glTF model of the banner into what the HOME menu wants, with pycgfx.

glTF cannot say some of what the HOME menu needs, so this adds it. It is run by
banner.sh, with pycgfx in PYTHONPATH.

Usage: python banner.py banner.gltf banner.cgfx
"""

import sys

import gltflib
import main as pycgfx
from cgfx.shared import StringTable
from cgfx.sobj import BillboardMode, BoneFlag

LIMIT = 512 * 1024
# Where the graphics chip wants textures: at multiples of this. pycgfx only
# keeps to 16, and the HOME menu freezes when a texture ends up in the second
# half of 64 bytes.
ALIGNMENT = 0x80
# What comes before the textures and the vertices, in the same section.
HEADER = 8
# What the graphics chip shows: the picture as it is, without light.
PICTURE = 0xFF3
UNCHANGED = 0xFFF
REPLACE = 0
STARTS = (
    BoneFlag.IsIdentity
    | BoneFlag.IsTranslateZero
    | BoneFlag.IsRotateZero
    | BoneFlag.IsScaleOne
    | BoneFlag.IsUniformScale
)


def padded(value):
    if isinstance(value, str):
        return value.encode() + b"\0"
    return value + b"\0" * (-len(value) % ALIGNMENT)


def prepare(table, offset):
    table.offset = offset
    table.padding = -(offset + table.total + HEADER) % ALIGNMENT
    table.total += table.padding
    return offset + table.total


StringTable.correct = staticmethod(padded)
StringTable.prepare = prepare


def convert(source, target):
    cgfx = pycgfx.convert_gltf(gltflib.GLTF.load(source, load_file_resources=True))
    model = cgfx.data.models["COMMON"]

    # What a part is like at the start says nothing about the rest of the animation.
    bones = list(model.skeleton.bones)
    for name in bones:
        model.skeleton.bones[name].flags &= ~STARTS

    # The HOME menu may stop working if a mesh does not name its bone.
    materials = list(model.materials)
    for mesh in model.meshes.data.contents:
        shape = model.shapes.data.contents[mesh.shape_index]
        [part] = shape.primitive_sets.data.contents
        [bone] = part.related_bones.data.contents
        mesh.mesh_node_name = bones[bone]
        mesh.name = shape.name = f"{bones[bone]}_{materials[mesh.material_index]}"
        # It turns the whole model around the vertical axis. The parts keep
        # facing the viewer instead.
        model.skeleton.bones[bones[bone]].billboard_mode = BillboardMode.YAxial

    for name in materials:
        combiners = model.materials[name].fragment_shader.texture_combiners
        combiners[0].src_rgb = combiners[0].src_alpha = PICTURE
        combiners[0].combine_rgb = combiners[0].combine_alpha = REPLACE
        for combiner in combiners[1:]:
            combiner.src_rgb = combiner.src_alpha = UNCHANGED
            combiner.combine_rgb = combiner.combine_alpha = REPLACE

    data = pycgfx.write(cgfx)
    if len(data) > LIMIT:
        sys.exit(f"{target} would be {len(data)} bytes, and {LIMIT} is the most")
    for name in cgfx.data.textures:
        place = data.index(cgfx.data.textures[name].pixel_based_image.data)
        if place % ALIGNMENT:
            sys.exit(f"{name} would be at {place:#x}, where the HOME menu freezes")
    with open(target, "wb") as file:
        file.write(data)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    convert(*sys.argv[1:])
