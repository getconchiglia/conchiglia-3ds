"""Turns the glTF model of the shell into what the HOME menu wants, with pycgfx.

glTF cannot say some of what the HOME menu needs, so this adds it. It is run by
banner.sh, with pycgfx in PYTHONPATH.

Usage: python banner.py shell.gltf shell.cgfx
"""

import sys

import gltflib
import main as pycgfx
from cgfx.shared import ColorFloat, StringTable, Vector3
from cgfx.sobj import BillboardMode

LIMIT = 512 * 1024
# Where the graphics chip wants textures: at multiples of this. pycgfx only
# keeps to 16, and the HOME menu freezes when a texture ends up in the second
# half of 64 bytes.
ALIGNMENT = 0x80
# What comes before the textures and the vertices, in the same section.
HEADER = 8
# From above, on the left, toward the shell.
LIGHT = Vector3(0.3, -0.4, -0.87)
BRIGHTNESS = ColorFloat(0.6, 0.6, 0.6, 1)
# What is not lit stays warm, not black.
SHADE = ColorFloat(0.6, 0.48, 0.5, 1)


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

    # The HOME menu turns the model around the vertical axis. These parts keep
    # facing the viewer instead.
    bones = list(model.skeleton.bones)
    for name in bones:
        if name.startswith(("Lower", "Upper")):
            model.skeleton.bones[name].billboard_mode = BillboardMode.YAxial

    # The HOME menu may stop working if a mesh does not name its bone.
    materials = list(model.materials)
    for mesh in model.meshes.data.contents:
        shape = model.shapes.data.contents[mesh.shape_index]
        [part] = shape.primitive_sets.data.contents
        [bone] = part.related_bones.data.contents
        mesh.mesh_node_name = bones[bone]
        mesh.name = shape.name = f"{bones[bone]}_{materials[mesh.material_index]}"

    for name in materials:
        model.materials[name].material_color.ambient = SHADE
    for name in cgfx.data.lights:
        light = cgfx.data.lights[name]
        light.position_or_direction = LIGHT
        light.diffuse = BRIGHTNESS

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
